//! Planificación pura de la promoción de un año escolar completo (ADR-0027).
//!
//! `plan` es una función determinista: recibe todo precargado en `PromotionInput`
//! y no toca la base de datos ni HTTP. La vista previa la ejecuta sobre la
//! conexión normal y el `POST` la recalcula dentro de la transacción, de modo
//! que lo anunciado es lo aplicado. Cero consultas por estudiante.

use std::collections::{HashMap, HashSet};

use loco_rs::prelude::*;
use sea_orm::{
    ActiveModelTrait, ActiveValue, ColumnTrait, ConnectionTrait, EntityTrait, QueryFilter,
    QuerySelect, entity::prelude::DateTimeWithTimeZone,
};
use uuid::Uuid;

use crate::{
    errors,
    models::{
        _entities::sea_orm_active_enums::{AcademicStage, EnrollmentStatus, SchoolYearStatus},
        academic_levels, courses, enrollments, people, school_years, students,
    },
    services::{
        audit::{self, AuditActor, AuditEvent, action},
        enrollments::{
            begin_txn, lock_school_year, progression::next_level, status::PROMOTABLE_STATUSES,
        },
    },
    views::academic_calendar::{
        PromoteYearCourseSummary, PromoteYearOmission, PromoteYearOptions,
        PromoteYearPreviewResponse, PromoteYearProposal, PromoteYearResponse,
    },
    views::enrollments::enrollment_status_to_str,
};

/// Identidad de un nivel académico, por `(etapa, número)` y no por nombre.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct LevelRef {
    pub id: Uuid,
    pub stage: AcademicStage,
    pub level_number: i16,
}

/// Curso destino con la información mínima para asignar y controlar cupo.
#[derive(Debug, Clone)]
pub(crate) struct CourseSlot {
    pub id: Uuid,
    pub level_id: Uuid,
    pub section: String,
    pub max_capacity: i32,
    pub active_enrollments: u64,
}

/// Matrícula candidata del año origen (ya filtrada por año y no borrada).
#[derive(Debug, Clone)]
pub(crate) struct Candidate {
    pub enrollment_id: Uuid,
    pub student_id: Uuid,
    /// `Apellidos, Nombres`: clave de orden estable para el reparto equilibrado.
    pub student_name: String,
    pub status: EnrollmentStatus,
    pub course_id: Uuid,
}

/// Todo lo que el planificador necesita, precargado en consultas agregadas.
#[derive(Debug, Default)]
pub(crate) struct PromotionInput {
    pub source_school_year_id: Uuid,
    pub target_school_year_id: Uuid,
    pub levels: Vec<LevelRef>,
    pub source_courses: HashMap<Uuid, CourseSlot>,
    pub target_courses: Vec<CourseSlot>,
    pub candidates: Vec<Candidate>,
    /// Estudiantes que ya tienen matrícula viva en el año destino.
    pub live_student_ids: HashSet<Uuid>,
    /// Re-mapeados revisados en la tabla de la preview: matrícula → curso.
    pub overrides: HashMap<Uuid, Uuid>,
    pub auto_expand_capacity: bool,
}

/// Por qué una matrícula no entra en el lote (texto estable para el DTO).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SkipReason {
    IneligibleStatus,
    AlreadyEnrolled,
    NotPromotableLevel,
    NoTargetCourse,
}

impl SkipReason {
    #[must_use]
    pub(crate) fn as_str(self) -> &'static str {
        match self {
            Self::IneligibleStatus => "ineligible_status",
            Self::AlreadyEnrolled => "already_enrolled",
            // Incluye el `promoted` de 6.º Grado: dato cerrado que no se auto-muta.
            Self::NotPromotableLevel => "not_promotable_level",
            Self::NoTargetCourse => "no_target_course",
        }
    }
}

/// Cómo se eligió el curso destino (texto estable para la auditoría y la UI).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum MappingReason {
    SameSection,
    UniqueSection,
    Balanced,
    Override,
}

impl MappingReason {
    #[must_use]
    pub(crate) fn as_str(self) -> &'static str {
        match self {
            Self::SameSection => "same_section",
            Self::UniqueSection => "unique_section",
            Self::Balanced => "balanced",
            Self::Override => "override",
        }
    }
}

#[derive(Debug, Clone)]
pub(crate) struct PlannedEnrollment {
    pub enrollment_id: Uuid,
    pub student_id: Uuid,
    pub student_name: String,
    pub source_course_id: Uuid,
    pub source_status: EnrollmentStatus,
    pub target_course_id: Uuid,
    pub mapping: MappingReason,
}

#[derive(Debug, Clone)]
pub(crate) struct SkippedEnrollment {
    pub enrollment_id: Uuid,
    pub student_name: String,
    pub status: EnrollmentStatus,
    pub reason: SkipReason,
}

/// Cupo de un curso destino que recibe estudiantes del lote.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct CourseCapacity {
    pub course_id: Uuid,
    pub planned_incoming: u64,
    pub current_active: u64,
    pub max_capacity: i32,
    pub free_slots: u64,
    pub capacity_deficit: u64,
    pub proposed_capacity: i32,
    pub can_auto_expand: bool,
}

#[derive(Debug, Default)]
pub(crate) struct YearPromotionPlan {
    pub source_school_year_id: Uuid,
    pub target_school_year_id: Uuid,
    pub planned: Vec<PlannedEnrollment>,
    pub skipped: Vec<SkippedEnrollment>,
    pub capacities: Vec<CourseCapacity>,
}

impl YearPromotionPlan {
    /// Cursos cuyo cupo debe ampliarse cuando `auto_expand_capacity` está activo.
    #[must_use]
    pub(crate) fn expanded_capacities(&self) -> Vec<&CourseCapacity> {
        self.capacities
            .iter()
            .filter(|capacity| capacity.capacity_deficit > 0)
            .collect()
    }
}

fn normalized_section(section: &str) -> String {
    section.trim().to_ascii_uppercase()
}

/// `U` primero, después `A`..`Z`, por último secciones legadas.
fn section_order(section: &str) -> (u8, String) {
    let normalized = normalized_section(section);
    if normalized == "U" {
        (0, String::new())
    } else if normalized.len() == 1 && normalized.as_bytes()[0].is_ascii_uppercase() {
        (1, normalized)
    } else {
        (2, normalized)
    }
}

fn push_skip(plan: &mut YearPromotionPlan, candidate: &Candidate, reason: SkipReason) {
    plan.skipped.push(SkippedEnrollment {
        enrollment_id: candidate.enrollment_id,
        student_name: candidate.student_name.clone(),
        status: candidate.status,
        reason,
    });
}

/// Calcula el plan sin escribir nada. Orden y reparto son deterministas.
#[must_use]
pub(crate) fn plan(input: &PromotionInput) -> YearPromotionPlan {
    let mut target_courses = input.target_courses.clone();
    target_courses.sort_by(|a, b| {
        a.level_id
            .cmp(&b.level_id)
            .then_with(|| section_order(&a.section).cmp(&section_order(&b.section)))
            .then_with(|| a.id.cmp(&b.id))
    });
    let mut by_level: HashMap<Uuid, Vec<&CourseSlot>> = HashMap::new();
    for course in &target_courses {
        by_level.entry(course.level_id).or_default().push(course);
    }

    let mut candidates: Vec<&Candidate> = input.candidates.iter().collect();
    candidates.sort_by(|a, b| {
        a.student_name
            .cmp(&b.student_name)
            .then_with(|| a.enrollment_id.cmp(&b.enrollment_id))
    });

    let mut result = YearPromotionPlan {
        source_school_year_id: input.source_school_year_id,
        target_school_year_id: input.target_school_year_id,
        ..YearPromotionPlan::default()
    };
    let mut round_robin: HashMap<Uuid, usize> = HashMap::new();

    for candidate in candidates {
        if !PROMOTABLE_STATUSES.contains(&candidate.status) {
            push_skip(&mut result, candidate, SkipReason::IneligibleStatus);
            continue;
        }
        if input.live_student_ids.contains(&candidate.student_id) {
            push_skip(&mut result, candidate, SkipReason::AlreadyEnrolled);
            continue;
        }
        let Some(source_course) = input.source_courses.get(&candidate.course_id) else {
            push_skip(&mut result, candidate, SkipReason::NoTargetCourse);
            continue;
        };
        let Some(source_level) = input
            .levels
            .iter()
            .find(|level| level.id == source_course.level_id)
        else {
            push_skip(&mut result, candidate, SkipReason::NoTargetCourse);
            continue;
        };

        let target_level = if candidate.status == EnrollmentStatus::Repeating {
            Some((source_level.stage, source_level.level_number))
        } else {
            next_level(source_level.stage, source_level.level_number)
        };
        let Some((stage, number)) = target_level else {
            push_skip(&mut result, candidate, SkipReason::NotPromotableLevel);
            continue;
        };
        let Some(target_level_id) = input
            .levels
            .iter()
            .find(|level| level.stage == stage && level.level_number == number)
            .map(|level| level.id)
        else {
            push_skip(&mut result, candidate, SkipReason::NoTargetCourse);
            continue;
        };
        let Some(slots) = by_level.get(&target_level_id) else {
            push_skip(&mut result, candidate, SkipReason::NoTargetCourse);
            continue;
        };

        let override_target = input
            .overrides
            .get(&candidate.enrollment_id)
            .and_then(|course_id| slots.iter().find(|course| course.id == *course_id));
        let same_section = normalized_section(&source_course.section);
        let (target, mapping) = if let Some(course) = override_target {
            (*course, MappingReason::Override)
        } else if let Some(course) = slots
            .iter()
            .find(|course| normalized_section(&course.section) == same_section)
        {
            (*course, MappingReason::SameSection)
        } else if slots.len() == 1 {
            (slots[0], MappingReason::UniqueSection)
        } else {
            let index = round_robin.entry(target_level_id).or_insert(0);
            let course = slots[*index % slots.len()];
            *index += 1;
            (course, MappingReason::Balanced)
        };

        result.planned.push(PlannedEnrollment {
            enrollment_id: candidate.enrollment_id,
            student_id: candidate.student_id,
            student_name: candidate.student_name.clone(),
            source_course_id: candidate.course_id,
            source_status: candidate.status,
            target_course_id: target.id,
            mapping,
        });
    }

    let mut incoming: HashMap<Uuid, u64> = HashMap::new();
    for enrollment in &result.planned {
        *incoming.entry(enrollment.target_course_id).or_insert(0) += 1;
    }
    let course_map: HashMap<Uuid, &CourseSlot> = target_courses
        .iter()
        .map(|course| (course.id, course))
        .collect();
    for (course_id, planned_incoming) in incoming {
        let Some(course) = course_map.get(&course_id) else {
            continue;
        };
        let max_capacity = u64::try_from(course.max_capacity).unwrap_or(0);
        let free_slots = max_capacity.saturating_sub(course.active_enrollments);
        let capacity_deficit = planned_incoming.saturating_sub(free_slots);
        let proposed_capacity = if input.auto_expand_capacity && capacity_deficit > 0 {
            course.max_capacity + i32::try_from(capacity_deficit).unwrap_or(i32::MAX)
        } else {
            course.max_capacity
        };
        result.capacities.push(CourseCapacity {
            course_id,
            planned_incoming,
            current_active: course.active_enrollments,
            max_capacity: course.max_capacity,
            free_slots,
            capacity_deficit,
            proposed_capacity,
            can_auto_expand: capacity_deficit > 0,
        });
    }
    result.capacities.sort_by_key(|capacity| capacity.course_id);
    result
}

/// Carga todo lo que el planificador necesita en consultas agregadas.
///
/// # Errors
///
/// `404` si algún año no existe; `409 source_year_not_closed` si el origen
/// sigue abierto; `409 school_year_closed` si el destino está cerrado; cualquier
/// fallo de base de datos.
pub(crate) async fn load_input(
    db: &impl ConnectionTrait,
    target_id: Uuid,
    opts: &PromoteYearOptions,
) -> Result<(PromotionInput, school_years::Model, school_years::Model)> {
    let target_year = school_years::Entity::find_by_id(target_id)
        .one(db)
        .await?
        .ok_or_else(|| errors::not_found_error("Target school year was not found"))?;
    if target_year.status == SchoolYearStatus::Closed {
        return Err(errors::business_conflict(
            "school_year_closed",
            "The school year is closed; writes are not allowed",
        ));
    }
    let source_year = school_years::Entity::find_by_id(opts.source_school_year_id)
        .one(db)
        .await?
        .ok_or_else(|| errors::not_found_error("Source school year was not found"))?;
    if source_year.status != SchoolYearStatus::Closed {
        return Err(errors::business_conflict(
            "source_year_not_closed",
            "The source school year must be closed before promoting a cohort",
        ));
    }

    let source_course_rows = courses::Entity::find()
        .filter(courses::Column::SchoolYearId.eq(source_year.id))
        .filter(courses::Column::DeletedAt.is_null())
        .all(db)
        .await?;
    let target_course_rows = courses::Entity::find()
        .filter(courses::Column::SchoolYearId.eq(target_year.id))
        .filter(courses::Column::DeletedAt.is_null())
        .all(db)
        .await?;
    let source_course_ids: Vec<Uuid> = source_course_rows.iter().map(|course| course.id).collect();
    let target_course_ids: Vec<Uuid> = target_course_rows.iter().map(|course| course.id).collect();
    let active_counts =
        crate::services::enrollments::courses::count_active_enrollments(db, &target_course_ids)
            .await?;

    let level_rows = academic_levels::Entity::find().all(db).await?;
    let levels: Vec<LevelRef> = level_rows
        .into_iter()
        .map(|level| LevelRef {
            id: level.id,
            stage: level.stage,
            level_number: level.level_number,
        })
        .collect();

    let source_courses: HashMap<Uuid, CourseSlot> = source_course_rows
        .into_iter()
        .map(|course| {
            (
                course.id,
                CourseSlot {
                    id: course.id,
                    level_id: course.academic_level_id,
                    section: course.section,
                    max_capacity: course.max_capacity,
                    active_enrollments: active_counts.get(&course.id).copied().unwrap_or(0),
                },
            )
        })
        .collect();
    let target_courses: Vec<CourseSlot> = target_course_rows
        .into_iter()
        .map(|course| CourseSlot {
            id: course.id,
            level_id: course.academic_level_id,
            section: course.section,
            max_capacity: course.max_capacity,
            active_enrollments: active_counts.get(&course.id).copied().unwrap_or(0),
        })
        .collect();

    let enrollment_rows = enrollments::Entity::find()
        .filter(enrollments::Column::CourseId.is_in(source_course_ids))
        .filter(enrollments::Column::DeletedAt.is_null())
        .all(db)
        .await?;
    let student_ids: Vec<Uuid> = enrollment_rows
        .iter()
        .map(|enrollment| enrollment.student_id)
        .collect::<HashSet<_>>()
        .into_iter()
        .collect();
    let student_rows = if student_ids.is_empty() {
        Vec::new()
    } else {
        students::Entity::find()
            .filter(students::Column::Id.is_in(student_ids))
            .all(db)
            .await?
    };
    let person_ids: Vec<Uuid> = student_rows
        .iter()
        .map(|student| student.person_id)
        .collect::<HashSet<_>>()
        .into_iter()
        .collect();
    let people_rows = if person_ids.is_empty() {
        Vec::new()
    } else {
        people::Entity::find()
            .filter(people::Column::Id.is_in(person_ids))
            .all(db)
            .await?
    };
    let people_map: HashMap<Uuid, people::Model> = people_rows
        .into_iter()
        .map(|person| (person.id, person))
        .collect();
    let student_names: HashMap<Uuid, String> = student_rows
        .into_iter()
        .map(|student| {
            let name = people_map
                .get(&student.person_id)
                .map(|person| {
                    format!(
                        "{}, {}",
                        person.last_names.trim(),
                        person.first_names.trim()
                    )
                })
                .unwrap_or_else(|| student.student_code.clone().unwrap_or_default());
            (student.id, name)
        })
        .collect();
    let candidates: Vec<Candidate> = enrollment_rows
        .into_iter()
        .map(|enrollment| Candidate {
            enrollment_id: enrollment.id,
            student_id: enrollment.student_id,
            student_name: student_names
                .get(&enrollment.student_id)
                .cloned()
                .unwrap_or_default(),
            status: enrollment.status,
            course_id: enrollment.course_id,
        })
        .collect();

    let live_student_ids: HashSet<Uuid> = if target_course_ids.is_empty() {
        HashSet::new()
    } else {
        enrollments::Entity::find()
            .select_only()
            .column(enrollments::Column::StudentId)
            .filter(enrollments::Column::SchoolYearId.eq(target_year.id))
            .filter(enrollments::Column::DeletedAt.is_null())
            .filter(crate::models::enrollments::reportable_status_condition())
            .into_tuple::<Uuid>()
            .all(db)
            .await?
            .into_iter()
            .collect()
    };
    let overrides: HashMap<Uuid, Uuid> = opts
        .mapping_overrides
        .iter()
        .filter(|item| target_course_ids.contains(&item.target_course_id))
        .map(|item| (item.enrollment_id, item.target_course_id))
        .collect();

    Ok((
        PromotionInput {
            source_school_year_id: source_year.id,
            target_school_year_id: target_year.id,
            levels,
            source_courses,
            target_courses,
            candidates,
            live_student_ids,
            overrides,
            auto_expand_capacity: opts.auto_expand_capacity,
        },
        source_year,
        target_year,
    ))
}

fn capacity_summary(capacity: &CourseCapacity) -> PromoteYearCourseSummary {
    PromoteYearCourseSummary {
        course_id: capacity.course_id,
        planned_incoming: capacity.planned_incoming,
        current_active: capacity.current_active,
        max_capacity: capacity.max_capacity,
        free_slots: capacity.free_slots,
        capacity_deficit: capacity.capacity_deficit,
        proposed_capacity: capacity.proposed_capacity,
        can_auto_expand: capacity.can_auto_expand,
    }
}

/// Vista previa de solo lectura. No muta ninguna fila.
///
/// # Errors
///
/// Los mismos que [`load_input`].
pub async fn preview(
    ctx: &AppContext,
    target_id: Uuid,
    opts: &PromoteYearOptions,
) -> Result<PromoteYearPreviewResponse> {
    let (input, source_year, target_year) = load_input(&ctx.db, target_id, opts).await?;
    let result = plan(&input);
    Ok(PromoteYearPreviewResponse {
        source_school_year_id: source_year.id,
        source_school_year_name: source_year.name,
        target_school_year_id: target_year.id,
        target_school_year_name: target_year.name,
        planned: result
            .planned
            .iter()
            .map(|item| PromoteYearProposal {
                enrollment_id: item.enrollment_id,
                student_id: item.student_id,
                student_name: item.student_name.clone(),
                source_course_id: item.source_course_id,
                source_status: enrollment_status_to_str(item.source_status).to_string(),
                target_course_id: item.target_course_id,
                mapping: item.mapping.as_str().to_string(),
            })
            .collect(),
        skipped: result
            .skipped
            .iter()
            .map(|item| PromoteYearOmission {
                enrollment_id: item.enrollment_id,
                student_name: item.student_name.clone(),
                status: enrollment_status_to_str(item.status).to_string(),
                reason: item.reason.as_str().to_string(),
            })
            .collect(),
        courses: result.capacities.iter().map(capacity_summary).collect(),
        planned_count: result.planned.len(),
        skipped_unresolved: result
            .skipped
            .iter()
            .filter(|item| item.reason == SkipReason::NotPromotableLevel)
            .count(),
        capacity_conflicts: result
            .capacities
            .iter()
            .filter(|item| item.capacity_deficit > 0)
            .count(),
    })
}

/// Aplica la promoción de año en una sola transacción con el año destino
/// bloqueado. La matrícula origen no se modifica.
///
/// # Errors
///
/// Los mismos que [`load_input`], más `409 course_capacity_exceeded` si no hay
/// cupo y `auto_expand_capacity` es `false`, o cualquier fallo de inserción.
pub async fn promote_year(
    ctx: &AppContext,
    target_id: Uuid,
    req: &crate::views::academic_calendar::PromoteYearRequest,
    actor: &AuditActor,
) -> Result<PromoteYearResponse> {
    let txn = begin_txn(ctx).await?;
    lock_school_year(&txn, target_id).await?;
    let (input, _source_year, _target_year) = load_input(&txn, target_id, req).await?;
    let plan = plan(&input);

    if !req.auto_expand_capacity
        && plan
            .capacities
            .iter()
            .any(|capacity| capacity.capacity_deficit > 0)
    {
        return Err(errors::business_conflict(
            "course_capacity_exceeded",
            "A target course has reached its maximum capacity",
        ));
    }

    // La ampliación ocurre dentro de la misma transacción que las matrículas:
    // si falla cualquiera, se revierte el cupo y todo el lote.
    let mut expanded_courses = Vec::new();
    if req.auto_expand_capacity {
        for capacity in plan.expanded_capacities() {
            let course = courses::Entity::find_by_id(capacity.course_id)
                .one(&txn)
                .await?
                .ok_or_else(|| errors::not_found_error("Target course was not found"))?;
            let mut active: courses::ActiveModel = course.clone().into();
            active.max_capacity = ActiveValue::Set(capacity.proposed_capacity);
            active.update(&txn).await?;
            audit::record(
                &txn,
                actor,
                &AuditEvent::new("courses", course.id, action::COURSE_CAPACITY_CHANGED)
                    .before(serde_json::json!({ "max_capacity": course.max_capacity }))
                    .after(serde_json::json!({
                        "max_capacity": capacity.proposed_capacity,
                        "reason": "promote_year",
                    })),
            )
            .await?;
            expanded_courses.push(capacity.course_id);
        }
    }

    let now: DateTimeWithTimeZone = chrono::Utc::now().into();
    let today = chrono::Local::now().date_naive();
    let mut created_enrollment_ids = Vec::with_capacity(plan.planned.len());
    for item in &plan.planned {
        let created = enrollments::ActiveModel {
            id: ActiveValue::Set(Uuid::new_v4()),
            student_id: ActiveValue::Set(item.student_id),
            school_year_id: ActiveValue::Set(target_id),
            course_id: ActiveValue::Set(item.target_course_id),
            status: ActiveValue::Set(EnrollmentStatus::Active),
            enrollment_date: ActiveValue::Set(today),
            withdrawal_date: ActiveValue::Set(None),
            created_at: ActiveValue::Set(now),
            updated_at: ActiveValue::Set(now),
            deleted_at: ActiveValue::Set(None),
        }
        .insert(&txn)
        .await?;
        created_enrollment_ids.push(created.id);
    }

    audit::record(
        &txn,
        actor,
        &AuditEvent::new("school_years", target_id, action::ENROLLMENT_PROMOTED_YEAR).after(
            serde_json::json!({
                "source_school_year_id": plan.source_school_year_id,
                "target_school_year_id": plan.target_school_year_id,
                "created": created_enrollment_ids.len(),
                "skipped_ineligible": plan.skipped.iter().filter(|item| item.reason == SkipReason::IneligibleStatus).count(),
                "skipped_already_enrolled": plan.skipped.iter().filter(|item| item.reason == SkipReason::AlreadyEnrolled).count(),
                "skipped_unresolved": plan.skipped.iter().filter(|item| matches!(item.reason, SkipReason::NotPromotableLevel | SkipReason::NoTargetCourse)).count(),
                "expanded_courses": expanded_courses.len(),
            }),
        ),
    )
    .await?;
    txn.commit().await?;

    Ok(PromoteYearResponse {
        created: created_enrollment_ids.len() as u64,
        skipped_ineligible: plan
            .skipped
            .iter()
            .filter(|item| item.reason == SkipReason::IneligibleStatus)
            .count() as u64,
        skipped_already_enrolled: plan
            .skipped
            .iter()
            .filter(|item| item.reason == SkipReason::AlreadyEnrolled)
            .count() as u64,
        skipped_unresolved: plan
            .skipped
            .iter()
            .filter(|item| {
                matches!(
                    item.reason,
                    SkipReason::NotPromotableLevel | SkipReason::NoTargetCourse
                )
            })
            .count() as u64,
        expanded_courses,
        created_enrollment_ids,
        courses: plan.capacities.iter().map(capacity_summary).collect(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn level(id: Uuid, stage: AcademicStage, level_number: i16) -> LevelRef {
        LevelRef {
            id,
            stage,
            level_number,
        }
    }

    fn course(id: Uuid, level_id: Uuid, section: &str, capacity: i32) -> CourseSlot {
        CourseSlot {
            id,
            level_id,
            section: section.to_string(),
            max_capacity: capacity,
            active_enrollments: 0,
        }
    }

    fn candidate(
        enrollment_id: Uuid,
        student_id: Uuid,
        name: &str,
        status: EnrollmentStatus,
        course_id: Uuid,
    ) -> Candidate {
        Candidate {
            enrollment_id,
            student_id,
            student_name: name.to_string(),
            status,
            course_id,
        }
    }

    #[test]
    fn maps_promoted_to_next_level_same_section() {
        let preschool_3 = Uuid::from_u128(3);
        let primary_1 = Uuid::from_u128(101);
        let source_course = Uuid::from_u128(201);
        let target_course = Uuid::from_u128(301);
        let enrollment = Uuid::from_u128(401);
        let input = PromotionInput {
            levels: vec![
                level(preschool_3, AcademicStage::Preschool, 3),
                level(primary_1, AcademicStage::Primary, 1),
            ],
            source_courses: HashMap::from([(
                source_course,
                course(source_course, preschool_3, "U", 30),
            )]),
            target_courses: vec![course(target_course, primary_1, "A", 30)],
            candidates: vec![candidate(
                enrollment,
                Uuid::from_u128(501),
                "García, Ana",
                EnrollmentStatus::Promoted,
                source_course,
            )],
            ..PromotionInput::default()
        };

        let result = plan(&input);
        assert_eq!(result.planned.len(), 1);
        assert_eq!(result.planned[0].target_course_id, target_course);
        assert_eq!(result.planned[0].mapping, MappingReason::UniqueSection);
    }

    #[test]
    fn splits_unique_section_with_balanced_round_robin() {
        let preschool_3 = Uuid::from_u128(3);
        let primary_1 = Uuid::from_u128(101);
        let source_course = Uuid::from_u128(201);
        let course_a = Uuid::from_u128(302);
        let course_b = Uuid::from_u128(303);
        let mut candidates = Vec::new();
        for index in 0..4 {
            candidates.push(candidate(
                Uuid::from_u128(400 + index),
                Uuid::from_u128(500 + index),
                &format!("Apellido{index}, Nombre"),
                EnrollmentStatus::Promoted,
                source_course,
            ));
        }
        let input = PromotionInput {
            levels: vec![
                level(preschool_3, AcademicStage::Preschool, 3),
                level(primary_1, AcademicStage::Primary, 1),
            ],
            source_courses: HashMap::from([(
                source_course,
                course(source_course, preschool_3, "U", 30),
            )]),
            // Orden de entrada inverso: el reparto debe ordenar por apellido.
            target_courses: vec![
                course(course_b, primary_1, "B", 30),
                course(course_a, primary_1, "A", 30),
            ],
            candidates: candidates.into_iter().rev().collect(),
            ..PromotionInput::default()
        };

        let result = plan(&input);
        let targets: Vec<Uuid> = result
            .planned
            .iter()
            .map(|enrollment| enrollment.target_course_id)
            .collect();
        assert_eq!(
            targets,
            vec![course_a, course_b, course_a, course_b],
            "el reparto es estable y alterno"
        );
        assert!(
            result
                .planned
                .iter()
                .all(|enrollment| enrollment.mapping == MappingReason::Balanced)
        );
    }

    #[test]
    fn repeating_stays_in_the_same_level_and_overrides_win() {
        let primary_4 = Uuid::from_u128(104);
        let source_a = Uuid::from_u128(201);
        let target_a = Uuid::from_u128(302);
        let target_b = Uuid::from_u128(303);
        let enrollment = Uuid::from_u128(401);
        let input = PromotionInput {
            levels: vec![level(primary_4, AcademicStage::Primary, 4)],
            source_courses: HashMap::from([(source_a, course(source_a, primary_4, "A", 30))]),
            target_courses: vec![
                course(target_a, primary_4, "A", 30),
                course(target_b, primary_4, "B", 30),
            ],
            candidates: vec![candidate(
                enrollment,
                Uuid::from_u128(501),
                "Pérez, Luis",
                EnrollmentStatus::Repeating,
                source_a,
            )],
            overrides: HashMap::from([(enrollment, target_b)]),
            ..PromotionInput::default()
        };

        let result = plan(&input);
        assert_eq!(result.planned[0].target_course_id, target_b);
        assert_eq!(result.planned[0].mapping, MappingReason::Override);
    }

    #[test]
    fn skips_ineligible_duplicates_and_sixth_grade_promoted() {
        let primary_6 = Uuid::from_u128(106);
        let source_course = Uuid::from_u128(201);
        let target_course = Uuid::from_u128(301);
        let promoted_sixth = Uuid::from_u128(401);
        let withdrawn = Uuid::from_u128(402);
        let duplicated = Uuid::from_u128(403);
        let input = PromotionInput {
            levels: vec![level(primary_6, AcademicStage::Primary, 6)],
            source_courses: HashMap::from([(
                source_course,
                course(source_course, primary_6, "U", 30),
            )]),
            target_courses: vec![course(target_course, primary_6, "U", 30)],
            candidates: vec![
                candidate(
                    promoted_sixth,
                    Uuid::from_u128(501),
                    "A, 6.º promovido",
                    EnrollmentStatus::Promoted,
                    source_course,
                ),
                candidate(
                    withdrawn,
                    Uuid::from_u128(502),
                    "B, retirada",
                    EnrollmentStatus::Withdrawn,
                    source_course,
                ),
                candidate(
                    duplicated,
                    Uuid::from_u128(503),
                    "C, ya matriculada",
                    EnrollmentStatus::Promoted,
                    source_course,
                ),
            ],
            live_student_ids: HashSet::from([Uuid::from_u128(503)]),
            ..PromotionInput::default()
        };

        let result = plan(&input);
        assert!(result.planned.is_empty());
        let reasons: Vec<SkipReason> = result
            .skipped
            .iter()
            .map(|skipped| skipped.reason)
            .collect();
        assert_eq!(
            reasons,
            vec![
                SkipReason::NotPromotableLevel,
                SkipReason::IneligibleStatus,
                SkipReason::AlreadyEnrolled,
            ]
        );
    }

    #[test]
    fn reports_capacity_deficit_and_proposed_capacity() {
        let preschool_3 = Uuid::from_u128(3);
        let primary_1 = Uuid::from_u128(101);
        let source_course = Uuid::from_u128(201);
        let target_course = Uuid::from_u128(301);
        let candidates = (0..32)
            .map(|index| {
                candidate(
                    Uuid::from_u128(400 + index),
                    Uuid::from_u128(500 + index),
                    &format!("Estudiante{index:02}"),
                    EnrollmentStatus::Promoted,
                    source_course,
                )
            })
            .collect();
        let input = PromotionInput {
            levels: vec![
                level(preschool_3, AcademicStage::Preschool, 3),
                level(primary_1, AcademicStage::Primary, 1),
            ],
            source_courses: HashMap::from([(
                source_course,
                course(source_course, preschool_3, "U", 30),
            )]),
            target_courses: vec![course(target_course, primary_1, "A", 30)],
            candidates,
            auto_expand_capacity: true,
            ..PromotionInput::default()
        };

        let result = plan(&input);
        assert_eq!(result.capacities.len(), 1);
        let capacity = &result.capacities[0];
        assert_eq!(capacity.planned_incoming, 32);
        assert_eq!(capacity.free_slots, 30);
        assert_eq!(capacity.capacity_deficit, 2);
        assert_eq!(capacity.proposed_capacity, 32);
        assert_eq!(result.expanded_capacities().len(), 1);
    }
}
