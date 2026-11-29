//! Clonación de estructura de un año escolar a otro (ADR-0026).
//!
//! `plan_clone` es la única proyección: lee el origen y el destino, decide qué
//! se crea y qué se omite, y no escribe. La vista previa la ejecuta sobre la
//! conexión normal y el `POST` la ejecuta dentro de la misma transacción que
//! después aplica, con el año destino bloqueado. Así lo anunciado es lo aplicado.
//!
//! Se copian cursos, pensum literal y, opcionalmente, equipo de aula y
//! especialistas. No se tocan `schedule_slots` (ADR-0022) ni `enrollments`
//! (ADR-0025).

use std::collections::{HashMap, HashSet};

use chrono::NaiveDate;
use loco_rs::prelude::*;
use sea_orm::{
    ActiveModelTrait, ActiveValue, ConnectionTrait, EntityTrait, QueryFilter,
    entity::prelude::DateTimeWithTimeZone,
};
use uuid::Uuid;

use crate::{
    errors,
    models::{
        _entities::sea_orm_active_enums::{EmployeeType, SchoolYearStatus},
        academic_levels, course_subjects, courses, employees, school_years, subjects,
        teacher_assignments,
    },
    services::{
        audit::{self, AuditActor, AuditEvent, action},
        enrollments::{
            PersonLookup, begin_txn, courses as course_service, ensure_homeroom_assignments,
            lock_school_year, pensum, sections, specialists, stage_uses_homeroom,
        },
    },
    views::academic_calendar::{
        ClonePlannedCourse, CloneSkippedCourse, CloneSkippedLevel, CloneSkippedTeacher,
        CloneStructureOptions, CloneStructurePreviewResponse, CloneStructureResponse,
    },
};

/// Curso origen que se creará en el destino.
#[derive(Debug, Clone)]
pub(crate) struct PlannedCourse {
    pub source: courses::Model,
    pub level: academic_levels::Model,
    pub section: String,
    pub max_capacity: i32,
    pub subjects: Vec<course_subjects::Model>,
    pub populate_from_catalog: bool,
    pub homeroom: Option<employees::Model>,
    pub assistant: Option<employees::Model>,
    pub substitute: Option<employees::Model>,
}

/// Especialista del año que se propagará al destino.
#[derive(Debug, Clone)]
pub(crate) struct PlannedSpecialist {
    pub subject: subjects::Model,
    pub employee: employees::Model,
}

/// Proyección completa de una clonación. Solo lectura.
#[derive(Debug)]
pub(crate) struct ClonePlan {
    pub source_year: school_years::Model,
    pub target_year: school_years::Model,
    pub courses: Vec<PlannedCourse>,
    /// Curso destino existente que debe normalizarse antes de insertar.
    pub section_renames: Vec<(courses::Model, String)>,
    pub specialists: Vec<PlannedSpecialist>,
    pub skipped_existing_courses: Vec<CloneSkippedCourse>,
    pub skipped_inactive_levels: Vec<CloneSkippedLevel>,
    pub skipped_inactive_teachers: Vec<CloneSkippedTeacher>,
    pub skipped_conflicting_teachers: Vec<CloneSkippedTeacher>,
    pub skipped_existing_specialists: usize,
}

fn normalized_section(section: &str) -> String {
    section.trim().to_ascii_uppercase()
}

/// `U` primero, después letras `A`..`Z` y por último secciones legadas.
fn section_sort_key(section: &str) -> (u8, String) {
    let normalized = normalized_section(section);
    if normalized == sections::UNIQUE_SECTION {
        (0, String::new())
    } else if normalized.len() == 1 && normalized.as_bytes()[0].is_ascii_uppercase() {
        (1, normalized)
    } else {
        (2, normalized)
    }
}

/// Un empleado dado de baja (`ended_on` vencido) es inactivo tanto si la baja
/// ya ocurrió hoy como si es anterior al inicio del año destino.
fn is_eligible_employee(
    employee: &employees::Model,
    today: NaiveDate,
    target_start: NaiveDate,
) -> bool {
    let still_employed = employee
        .ended_on
        .is_none_or(|ended| ended > today && ended > target_start);
    employee.deleted_at.is_none()
        && still_employed
        && matches!(
            employee.employee_type,
            EmployeeType::Teacher | EmployeeType::Coordinator | EmployeeType::Director
        )
}

fn inactive_reason(
    employee: &employees::Model,
    today: NaiveDate,
    target_start: NaiveDate,
) -> &'static str {
    let ended = employee
        .ended_on
        .is_some_and(|ended| ended <= today || ended <= target_start);
    if employee.deleted_at.is_some() || ended {
        "inactive"
    } else {
        "not_eligible"
    }
}

fn employee_name(employee: &employees::Model, people: &PersonLookup) -> String {
    people
        .get(employee.person_id)
        .map(|person| format!("{} {}", person.first_names, person.last_names))
        .unwrap_or_else(|| {
            employee
                .employee_code
                .clone()
                .unwrap_or_else(|| employee.id.to_string())
        })
}

#[allow(clippy::too_many_arguments)]
fn push_teacher_skip(
    target: &mut Vec<CloneSkippedTeacher>,
    source_course_id: Uuid,
    employee_id: Uuid,
    role: &'static str,
    name: String,
    reason: &'static str,
) {
    target.push(CloneSkippedTeacher {
        source_course_id,
        employee_id,
        role: role.to_string(),
        name,
        reason: reason.to_string(),
    });
}

/// Calcula la clonación sin escribir. Es la proyección compartida por la
/// vista previa y por la transacción de clonación.
///
/// # Errors
///
/// `400` si origen y destino coinciden; `404` si algún año no existe;
/// `409 school_year_closed` / `school_year_not_planned` si el destino no está
/// `planned`; cuando falla alguna consulta.
pub(crate) async fn plan_clone(
    db: &impl ConnectionTrait,
    target_id: Uuid,
    options: &CloneStructureOptions,
) -> Result<ClonePlan> {
    options
        .validate(target_id)
        .map_err(errors::validation_error)?;

    let source_year = school_years::Entity::find_by_id(options.source_school_year_id)
        .one(db)
        .await?
        .ok_or_else(|| errors::not_found_error("Source school year was not found"))?;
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
    if target_year.status != SchoolYearStatus::Planned {
        return Err(errors::business_conflict(
            "school_year_not_planned",
            "Structure can only be cloned into a planned school year",
        ));
    }

    let today = chrono::Local::now().date_naive();
    let target_start = target_year.start_date;

    let source_courses = courses::Model::list_active_for_year(db, source_year.id).await?;
    let target_courses = courses::Model::list_active_for_year(db, target_year.id).await?;

    let mut level_ids: Vec<Uuid> = source_courses
        .iter()
        .map(|course| course.academic_level_id)
        .collect();
    level_ids.sort_unstable();
    level_ids.dedup();
    let levels = academic_levels::Entity::find()
        .filter(academic_levels::Column::Id.is_in(level_ids))
        .all(db)
        .await?;
    let level_map: HashMap<Uuid, academic_levels::Model> =
        levels.into_iter().map(|level| (level.id, level)).collect();

    // Un solo viaje para todo el pensum de los cursos origen.
    let source_course_ids: Vec<Uuid> = source_courses.iter().map(|course| course.id).collect();
    let mut subjects_by_course: HashMap<Uuid, Vec<course_subjects::Model>> = HashMap::new();
    if !source_course_ids.is_empty() {
        for (course_subject, _) in
            course_subjects::Model::list_active_for_courses(db, &source_course_ids).await?
        {
            subjects_by_course
                .entry(course_subject.course_id)
                .or_default()
                .push(course_subject);
        }
    }

    // Especialistas del año origen, agrupados por (materia, docente).
    let mut specialist_pairs: Vec<(subjects::Model, Uuid, Uuid)> = Vec::new();
    let mut employee_ids: Vec<Uuid> = Vec::new();
    if options.copy_homeroom_team {
        employee_ids.extend(source_courses.iter().flat_map(|course| {
            [
                course.homeroom_teacher_id,
                course.assistant_teacher_id,
                course.substitute_teacher_id,
            ]
            .into_iter()
            .flatten()
        }));
    }
    if options.copy_specialists {
        let rows = specialists::year_course_subjects(db, source_year.id).await?;
        let specialty_ids: Vec<Uuid> = rows
            .iter()
            .filter(|row| row.subject.is_specialty)
            .map(|row| row.course_subject.id)
            .collect();
        let assignments =
            teacher_assignments::Model::list_active_primary_in_courses(db, &specialty_ids, None)
                .await?;
        let row_by_course_subject: HashMap<Uuid, &specialists::YearCourseSubject> = rows
            .iter()
            .map(|row| (row.course_subject.id, row))
            .collect();
        let mut seen = HashSet::new();
        for assignment in assignments {
            let Some(row) = row_by_course_subject.get(&assignment.course_subject_id) else {
                continue;
            };
            if !seen.insert((row.subject.id, assignment.employee_id)) {
                continue;
            }
            employee_ids.push(assignment.employee_id);
            specialist_pairs.push((row.subject.clone(), assignment.employee_id, row.course.id));
        }
    }
    employee_ids.sort_unstable();
    employee_ids.dedup();
    let employees = if employee_ids.is_empty() {
        Vec::new()
    } else {
        employees::Entity::find()
            .filter(employees::Column::Id.is_in(employee_ids))
            .all(db)
            .await?
    };
    let employee_map: HashMap<Uuid, employees::Model> = employees
        .into_iter()
        .map(|employee| (employee.id, employee))
        .collect();
    let person_lookup =
        PersonLookup::load(db, employee_map.values().map(|employee| employee.person_id)).await?;

    // Cargos ya ocupados en el año destino: nadie se duplica por clonación.
    let mut occupied_roles: HashSet<Uuid> = HashSet::new();
    for course in &target_courses {
        occupied_roles.extend(
            [
                course.homeroom_teacher_id,
                course.assistant_teacher_id,
                course.substitute_teacher_id,
            ]
            .into_iter()
            .flatten(),
        );
    }

    let mut source_by_level: HashMap<Uuid, Vec<&courses::Model>> = HashMap::new();
    for course in &source_courses {
        source_by_level
            .entry(course.academic_level_id)
            .or_default()
            .push(course);
    }
    let mut target_by_level: HashMap<Uuid, Vec<&courses::Model>> = HashMap::new();
    for course in &target_courses {
        target_by_level
            .entry(course.academic_level_id)
            .or_default()
            .push(course);
    }

    let mut plan = ClonePlan {
        source_year,
        target_year,
        courses: Vec::new(),
        section_renames: Vec::new(),
        specialists: Vec::new(),
        skipped_existing_courses: Vec::new(),
        skipped_inactive_levels: Vec::new(),
        skipped_inactive_teachers: Vec::new(),
        skipped_conflicting_teachers: Vec::new(),
        skipped_existing_specialists: 0,
    };
    let mut ordered_level_ids: Vec<Uuid> = source_by_level.keys().copied().collect();
    ordered_level_ids.sort_by_key(|id| {
        level_map
            .get(id)
            .map(|level| (level.stage_order, level.level_number, *id))
            .unwrap_or_default()
    });

    for level_id in ordered_level_ids {
        let Some(level) = level_map.get(&level_id) else {
            continue;
        };
        let mut source_level_courses = source_by_level.remove(&level_id).unwrap_or_default();
        source_level_courses.sort_by(|left, right| {
            section_sort_key(&left.section)
                .cmp(&section_sort_key(&right.section))
                .then(left.id.cmp(&right.id))
        });
        if !level.is_active {
            plan.skipped_inactive_levels.push(CloneSkippedLevel {
                level_id: level.id,
                level_name: level.name.clone(),
                courses: source_level_courses.len(),
            });
            continue;
        }

        let destination = target_by_level.get(&level_id).cloned().unwrap_or_default();
        let existing_sections: Vec<String> = destination
            .iter()
            .map(|course| normalized_section(&course.section))
            .collect();
        let normalization = sections::normalize_sections(&existing_sections).map_err(|_| {
            errors::business_conflict(
                "course_max_sections_reached",
                "The school year and level already have the maximum number of sections (A-Z)",
            )
        })?;
        for rename in &normalization.renames {
            if let Some(course) = destination
                .iter()
                .find(|course| normalized_section(&course.section) == rename.current)
            {
                plan.section_renames
                    .push(((*course).clone(), rename.target.clone()));
            }
        }
        let mut occupied_sections: HashSet<String> = existing_sections.into_iter().collect();
        for rename in &normalization.renames {
            occupied_sections.remove(&rename.current);
            occupied_sections.insert(rename.target.clone());
        }

        for course in source_level_courses {
            let section = normalized_section(&course.section);
            if occupied_sections.contains(&section) {
                plan.skipped_existing_courses.push(CloneSkippedCourse {
                    source_course_id: course.id,
                    level_id: level.id,
                    level_name: level.name.clone(),
                    section: section.clone(),
                    reason: "already_exists".to_string(),
                });
                continue;
            }
            // `U` es exclusiva: solo puede convivir con un año vacío.
            if section == sections::UNIQUE_SECTION && !occupied_sections.is_empty() {
                plan.skipped_existing_courses.push(CloneSkippedCourse {
                    source_course_id: course.id,
                    level_id: level.id,
                    level_name: level.name.clone(),
                    section: section.clone(),
                    reason: "unique_section_conflict".to_string(),
                });
                continue;
            }

            let subjects = subjects_by_course.remove(&course.id).unwrap_or_default();
            let populate_from_catalog = subjects.is_empty();
            let mut homeroom = None;
            let mut assistant = None;
            let mut substitute = None;
            if options.copy_homeroom_team {
                for (employee_id, role, slot) in [
                    (course.homeroom_teacher_id, "homeroom", &mut homeroom),
                    (course.assistant_teacher_id, "assistant", &mut assistant),
                    (course.substitute_teacher_id, "substitute", &mut substitute),
                ] {
                    let Some(employee_id) = employee_id else {
                        continue;
                    };
                    match employee_map.get(&employee_id) {
                        Some(employee) if is_eligible_employee(employee, today, target_start) => {
                            if occupied_roles.contains(&employee_id) {
                                push_teacher_skip(
                                    &mut plan.skipped_conflicting_teachers,
                                    course.id,
                                    employee_id,
                                    role,
                                    employee_name(employee, &person_lookup),
                                    "already_assigned_in_year",
                                );
                            } else {
                                occupied_roles.insert(employee_id);
                                *slot = Some(employee.clone());
                            }
                        }
                        Some(employee) => push_teacher_skip(
                            &mut plan.skipped_inactive_teachers,
                            course.id,
                            employee_id,
                            role,
                            employee_name(employee, &person_lookup),
                            inactive_reason(employee, today, target_start),
                        ),
                        None => push_teacher_skip(
                            &mut plan.skipped_inactive_teachers,
                            course.id,
                            employee_id,
                            role,
                            employee_id.to_string(),
                            "inactive",
                        ),
                    }
                }
            }

            plan.courses.push(PlannedCourse {
                source: course.clone(),
                level: level.clone(),
                section,
                max_capacity: if options.copy_capacity {
                    course.max_capacity
                } else {
                    30
                },
                subjects,
                populate_from_catalog,
                homeroom,
                assistant,
                substitute,
            });
            occupied_sections.insert(
                plan.courses
                    .last()
                    .expect("course just pushed")
                    .section
                    .clone(),
            );
        }
    }

    if options.copy_specialists {
        for (subject, employee_id, source_course_id) in specialist_pairs {
            let Some(employee) = employee_map.get(&employee_id) else {
                push_teacher_skip(
                    &mut plan.skipped_inactive_teachers,
                    source_course_id,
                    employee_id,
                    "specialist",
                    employee_id.to_string(),
                    "inactive",
                );
                continue;
            };
            if !is_eligible_employee(employee, today, target_start) {
                push_teacher_skip(
                    &mut plan.skipped_inactive_teachers,
                    source_course_id,
                    employee_id,
                    "specialist",
                    employee_name(employee, &person_lookup),
                    inactive_reason(employee, today, target_start),
                );
                continue;
            }
            // El candidato puede ya impartir la materia en alguna sección del
            // año destino aunque otro docente tenga el cargo en otra: eso es
            // idempotencia, no un conflicto. Se comprueba ANTES de los cargos
            // de aula para que el motivo informado no dependa del orden en que
            // se crearon las asignaciones (ADR-0011, regla C intacta: si solo
            // imparte la materia otro docente, se reporta como conflicto).
            let holders =
                specialists::year_specialist_ids_for_subject(db, plan.target_year.id, subject.id)
                    .await?;
            if holders.contains(&employee_id) {
                plan.skipped_existing_specialists += 1;
                continue;
            }
            if occupied_roles.contains(&employee_id) {
                push_teacher_skip(
                    &mut plan.skipped_conflicting_teachers,
                    source_course_id,
                    employee_id,
                    "specialist",
                    employee_name(employee, &person_lookup),
                    "already_assigned_in_year",
                );
                continue;
            }
            if !holders.is_empty() {
                push_teacher_skip(
                    &mut plan.skipped_conflicting_teachers,
                    source_course_id,
                    employee_id,
                    "specialist",
                    employee_name(employee, &person_lookup),
                    "specialty_already_assigned_in_year",
                );
                continue;
            }
            occupied_roles.insert(employee_id);
            plan.specialists.push(PlannedSpecialist {
                subject,
                employee: employee.clone(),
            });
        }
    }

    Ok(plan)
}

fn build_preview(plan: &ClonePlan) -> CloneStructurePreviewResponse {
    CloneStructurePreviewResponse {
        source_school_year_id: plan.source_year.id,
        source_school_year_name: plan.source_year.name.clone(),
        target_school_year_id: plan.target_year.id,
        target_school_year_name: plan.target_year.name.clone(),
        planned_courses: plan
            .courses
            .iter()
            .map(|course| ClonePlannedCourse {
                source_course_id: course.source.id,
                level_id: course.level.id,
                level_name: course.level.name.clone(),
                section: course.section.clone(),
                subjects: course.subjects.len(),
            })
            .collect(),
        planned_team_members: plan
            .courses
            .iter()
            .map(|course| {
                usize::from(course.homeroom.is_some())
                    + usize::from(course.assistant.is_some())
                    + usize::from(course.substitute.is_some())
            })
            .sum(),
        planned_specialists: plan.specialists.len(),
        skipped_existing_courses: plan.skipped_existing_courses.clone(),
        skipped_inactive_levels: plan.skipped_inactive_levels.clone(),
        skipped_inactive_teachers: plan.skipped_inactive_teachers.clone(),
        skipped_conflicting_teachers: plan.skipped_conflicting_teachers.clone(),
        skipped_existing_specialists: plan.skipped_existing_specialists,
    }
}

/// Vista previa de solo lectura. No muta ninguna fila.
///
/// # Errors
///
/// Los mismos que [`plan_clone`].
pub async fn preview(
    ctx: &AppContext,
    target_id: Uuid,
    query: &CloneStructureOptions,
) -> Result<CloneStructurePreviewResponse> {
    let plan = plan_clone(&ctx.db, target_id, query).await?;
    Ok(build_preview(&plan))
}

/// Aplica la proyección en una sola transacción con el año destino bloqueado.
///
/// # Errors
///
/// Los mismos que [`plan_clone`], más cualquier fallo de inserción.
pub async fn clone_structure(
    ctx: &AppContext,
    target_id: Uuid,
    req: &CloneStructureOptions,
    actor: &AuditActor,
) -> Result<CloneStructureResponse> {
    let txn = begin_txn(ctx).await?;
    lock_school_year(&txn, target_id).await?;
    let plan = plan_clone(&txn, target_id, req).await?;
    let result = apply_clone(&txn, plan, actor).await?;
    txn.commit().await?;
    Ok(result)
}

async fn apply_clone(
    txn: &sea_orm::DatabaseTransaction,
    plan: ClonePlan,
    actor: &AuditActor,
) -> Result<CloneStructureResponse> {
    let now: DateTimeWithTimeZone = chrono::Utc::now().into();
    let today = chrono::Local::now().date_naive();
    let mut result = CloneStructureResponse {
        created_courses: 0,
        created_course_subjects: 0,
        created_team_members: plan
            .courses
            .iter()
            .map(|course| {
                usize::from(course.homeroom.is_some())
                    + usize::from(course.assistant.is_some())
                    + usize::from(course.substitute.is_some())
            })
            .sum(),
        created_specialists: 0,
        renamed_existing_courses: 0,
        created_course_ids: Vec::new(),
        skipped_existing_courses: plan.skipped_existing_courses.clone(),
        skipped_inactive_levels: plan.skipped_inactive_levels.clone(),
        skipped_inactive_teachers: plan.skipped_inactive_teachers.clone(),
        skipped_conflicting_teachers: plan.skipped_conflicting_teachers.clone(),
        skipped_existing_specialists: plan.skipped_existing_specialists,
    };

    // Normaliza una `U` legada que conviva con letras en el destino.
    for (course, target_section) in &plan.section_renames {
        let mut active: courses::ActiveModel = course.clone().into();
        active.section = ActiveValue::Set(target_section.clone());
        active
            .update(txn)
            .await
            .map_err(course_service::map_course_unique)?;
        result.renamed_existing_courses += 1;
    }

    for course in &plan.courses {
        let homeroom_id = course.homeroom.as_ref().map(|employee| employee.id);
        let created = courses::ActiveModel {
            id: ActiveValue::Set(Uuid::new_v4()),
            school_year_id: ActiveValue::Set(plan.target_year.id),
            academic_level_id: ActiveValue::Set(course.level.id),
            section: ActiveValue::Set(course.section.clone()),
            homeroom_teacher_id: ActiveValue::Set(homeroom_id),
            max_capacity: ActiveValue::Set(course.max_capacity),
            assistant_teacher_id: ActiveValue::Set(course.assistant.as_ref().map(|e| e.id)),
            substitute_teacher_id: ActiveValue::Set(course.substitute.as_ref().map(|e| e.id)),
            created_at: ActiveValue::Set(now),
            updated_at: ActiveValue::Set(now),
            deleted_at: ActiveValue::Set(None),
        }
        .insert(txn)
        .await
        .map_err(course_service::map_course_unique)?;
        result.created_courses += 1;
        result.created_course_ids.push(created.id);

        if course.populate_from_catalog {
            result.created_course_subjects +=
                course_service::populate_from_catalog(txn, created.id, course.level.stage, now)
                    .await?;
        } else {
            result.created_course_subjects +=
                pensum::copy_from(txn, created.id, &course.subjects, now).await?;
        }

        if stage_uses_homeroom(course.level.stage)
            && let Some(homeroom_id) = homeroom_id
        {
            ensure_homeroom_assignments(txn, created.id, homeroom_id, today, now).await?;
        }
    }

    for specialist in &plan.specialists {
        let applied = specialists::apply_year_specialist(
            txn,
            plan.target_year.id,
            &specialist.subject,
            specialist.employee.id,
            today,
            now,
            None,
        )
        .await?;
        result.created_specialists += applied.assignments;
    }

    audit::record(
        txn,
        actor,
        &AuditEvent::new(
            "school_years",
            plan.target_year.id,
            action::SCHOOL_YEAR_STRUCTURE_CLONED,
        )
        .before(serde_json::json!({
            "source_school_year_id": plan.source_year.id,
        }))
        .after(serde_json::json!({
            "created_courses": result.created_courses,
            "created_course_subjects": result.created_course_subjects,
            "created_team_members": result.created_team_members,
            "created_specialists": result.created_specialists,
            "skipped_existing_courses": result.skipped_existing_courses.len(),
            "skipped_inactive_teachers": result.skipped_inactive_teachers.len(),
            "skipped_conflicting_teachers": result.skipped_conflicting_teachers.len(),
            "skipped_existing_specialists": result.skipped_existing_specialists,
        })),
    )
    .await?;

    Ok(result)
}
