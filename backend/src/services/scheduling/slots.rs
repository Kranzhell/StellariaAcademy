//! Casos de uso de horarios: bloques semanales.
//!
//! La anti-solape se valida dentro de una transacción. Antes de leer los
//! candidatos se bloquean con `FOR UPDATE` las filas padre (curso, empleado y
//! aula) en un orden fijo; así dos peticiones concurrentes con el mismo curso,
//! docente o aula se serializan sin necesidad de `EXCLUDE USING gist`.
//!
//! Semántica de lapso: un bloque anual (`term_id IS NULL`) ocupa la franja
//! durante todo el año y por eso solapa con cualquier lapso; dos bloques de
//! lapsos distintos no se consideran solapados.

use std::collections::{HashMap, HashSet};

use chrono::NaiveTime;
use loco_rs::prelude::*;
use sea_orm::{
    ActiveModelTrait, ActiveValue, ColumnTrait, ConnectionTrait, EntityTrait, QueryFilter,
    QuerySelect, entity::prelude::DateTimeWithTimeZone,
};
use uuid::Uuid;

use crate::{
    errors,
    models::{
        _entities::sea_orm_active_enums::TeacherAssignmentStatus,
        academic_levels, academic_terms, classrooms, course_subjects, courses, employees, people,
        schedule_slots::{ActiveModel, Model, SlotFilters, SlotVisibility},
        school_years, subjects, teacher_assignments,
    },
    services::teaching::teacher_scope::TeacherScope,
    services::{enrollments::ensure_year_open, scheduling::begin_txn},
    views::{
        common::Page,
        enrollments::EnrollmentCourseSummary,
        scheduling::{
            CreateScheduleSlotRequest, ListScheduleSlotsQuery, ScheduleSlotResponse, SlotRelations,
            UpdateScheduleSlotRequest,
        },
    },
};

/// Crea un bloque horario derivando el año del curso y el docente de la
/// asignación.
///
/// # Errors
///
/// `404` si el curso, la materia, la asignación, el lapso o el aula no
/// existen; `400` si alguna referencia es inconsistente; `409
/// school_year_closed`, `409 teacher_assignment_not_active`, `409
/// classroom_not_active` o uno de los tres conflictos de solape.
pub async fn create(
    ctx: &AppContext,
    req: &CreateScheduleSlotRequest,
) -> Result<ScheduleSlotResponse> {
    let course = courses::Model::find_active_by_id(&ctx.db, req.course_id).await?;
    ensure_year_open(&ctx.db, course.school_year_id).await?;
    let course_subject =
        course_subjects::Model::find_active_in_course(&ctx.db, course.id, req.course_subject_id)
            .await?;
    let assignment =
        load_active_assignment(&ctx.db, req.teacher_assignment_id, course_subject.id).await?;
    ensure_term_in_year(&ctx.db, req.term_id, course.school_year_id).await?;
    if let Some(classroom_id) = req.classroom_id {
        ensure_classroom_active(&ctx.db, classroom_id).await?;
    }

    let now: DateTimeWithTimeZone = chrono::Utc::now().into();
    let txn = begin_txn(ctx).await?;
    ensure_year_open(&txn, course.school_year_id).await?;
    lock_parents(&txn, course.id, assignment.employee_id, req.classroom_id).await?;

    let candidates = Model::list_overlap_candidates(
        &txn,
        course.school_year_id,
        req.day_of_week,
        course.id,
        assignment.employee_id,
        req.classroom_id,
        None,
    )
    .await?;
    ensure_no_overlap(
        &candidates,
        req.term_id,
        req.starts_at,
        req.ends_at,
        course.id,
        assignment.employee_id,
        req.classroom_id,
    )?;

    let model = ActiveModel {
        id: ActiveValue::Set(Uuid::new_v4()),
        school_year_id: ActiveValue::Set(course.school_year_id),
        term_id: ActiveValue::Set(req.term_id),
        course_id: ActiveValue::Set(course.id),
        course_subject_id: ActiveValue::Set(course_subject.id),
        teacher_assignment_id: ActiveValue::Set(assignment.id),
        teacher_employee_id: ActiveValue::Set(assignment.employee_id),
        classroom_id: ActiveValue::Set(req.classroom_id),
        day_of_week: ActiveValue::Set(req.day_of_week),
        starts_at: ActiveValue::Set(req.starts_at),
        ends_at: ActiveValue::Set(req.ends_at),
        created_at: ActiveValue::Set(now),
        updated_at: ActiveValue::Set(now),
        deleted_at: ActiveValue::Set(None),
    }
    .insert(&txn)
    .await?;
    txn.commit().await?;

    let relations = Relations::load(&ctx.db, std::slice::from_ref(&model)).await?;
    Ok(relations.response(&model))
}

/// Lista bloques activos paginados. Con `scope` (Docente autenticado) solo se
/// devuelven sus asignaciones directas y las secciones donde es guía.
pub async fn list(
    ctx: &AppContext,
    query: &ListScheduleSlotsQuery,
    scope: Option<&TeacherScope>,
) -> Result<Page<ScheduleSlotResponse>> {
    let visibility = scope.map(|scope| SlotVisibility {
        course_subject_ids: scope.direct_course_subject_ids().to_vec(),
        course_ids: scope.homeroom_course_ids().to_vec(),
    });
    let filters = SlotFilters {
        school_year_id: query.school_year_id,
        term_id: query.term_id,
        course_id: query.course_id,
        // El alcance manda: un docente no puede filtrar la agenda de otro.
        teacher_employee_id: if scope.is_some() {
            None
        } else {
            query.teacher_employee_id
        },
        classroom_id: query.classroom_id,
        day_of_week: query.day_of_week,
    };
    let page = Model::paginate_active(
        &ctx.db,
        &query.pagination,
        &filters,
        query.q.as_deref(),
        visibility.as_ref(),
    )
    .await?;
    let relations = Relations::load(&ctx.db, &page.page).await?;
    Ok(Page::map(page, |slot| relations.response(&slot)))
}

/// Devuelve un bloque activo por id. Un Docente solo ve bloques dentro de su
/// alcance; fuera de él la respuesta es `404` para no filtrar existencia.
///
/// # Errors
///
/// `404` si no existe, está borrado o queda fuera del alcance docente.
pub async fn get(
    ctx: &AppContext,
    id: Uuid,
    scope: Option<&TeacherScope>,
) -> Result<ScheduleSlotResponse> {
    let slot = Model::find_active_by_id(&ctx.db, id).await?;
    if let Some(scope) = scope
        && !scope.can_view_slot(&slot)
    {
        return Err(errors::not_found_error("Schedule slot was not found"));
    }
    let relations = Relations::load(&ctx.db, std::slice::from_ref(&slot)).await?;
    Ok(relations.response(&slot))
}

/// Edita la franja, el día, el lapso y el aula de un bloque activo.
///
/// # Errors
///
/// `404` si no existe o está borrado; `400` si el resultado es inconsistente;
/// `409 school_year_closed`, `409 classroom_not_active` o un conflicto de
/// solape.
pub async fn update(
    ctx: &AppContext,
    id: Uuid,
    req: &UpdateScheduleSlotRequest,
) -> Result<ScheduleSlotResponse> {
    let slot = Model::find_active_by_id(&ctx.db, id).await?;
    ensure_year_open(&ctx.db, slot.school_year_id).await?;

    let term_id = req.term_id.unwrap_or(slot.term_id);
    let classroom_id = req.classroom_id.unwrap_or(slot.classroom_id);
    let day_of_week = req.day_of_week.unwrap_or(slot.day_of_week);
    let starts_at = req.starts_at.unwrap_or(slot.starts_at);
    let ends_at = req.ends_at.unwrap_or(slot.ends_at);
    if starts_at >= ends_at {
        return Err(errors::validation_error(
            "starts_at must be earlier than ends_at",
        ));
    }
    ensure_term_in_year(&ctx.db, term_id, slot.school_year_id).await?;
    if let Some(classroom_id) = classroom_id {
        ensure_classroom_active(&ctx.db, classroom_id).await?;
    }

    let now: DateTimeWithTimeZone = chrono::Utc::now().into();
    let txn = begin_txn(ctx).await?;
    ensure_year_open(&txn, slot.school_year_id).await?;
    lock_parents(&txn, slot.course_id, slot.teacher_employee_id, classroom_id).await?;

    let candidates = Model::list_overlap_candidates(
        &txn,
        slot.school_year_id,
        day_of_week,
        slot.course_id,
        slot.teacher_employee_id,
        classroom_id,
        Some(slot.id),
    )
    .await?;
    ensure_no_overlap(
        &candidates,
        term_id,
        starts_at,
        ends_at,
        slot.course_id,
        slot.teacher_employee_id,
        classroom_id,
    )?;

    let mut active: ActiveModel = slot.into();
    active.term_id = ActiveValue::Set(term_id);
    active.classroom_id = ActiveValue::Set(classroom_id);
    active.day_of_week = ActiveValue::Set(day_of_week);
    active.starts_at = ActiveValue::Set(starts_at);
    active.ends_at = ActiveValue::Set(ends_at);
    active.updated_at = ActiveValue::Set(now);
    let updated = active.update(&txn).await?;
    txn.commit().await?;

    let relations = Relations::load(&ctx.db, std::slice::from_ref(&updated)).await?;
    Ok(relations.response(&updated))
}

/// Aplica soft-delete a un bloque activo.
///
/// # Errors
///
/// `404` si no existe o ya estaba borrado; `409 school_year_closed`.
pub async fn delete(ctx: &AppContext, id: Uuid) -> Result<()> {
    let slot = Model::find_active_by_id(&ctx.db, id).await?;
    ensure_year_open(&ctx.db, slot.school_year_id).await?;

    let now: DateTimeWithTimeZone = chrono::Utc::now().into();
    let txn = begin_txn(ctx).await?;
    ensure_year_open(&txn, slot.school_year_id).await?;
    let mut active: ActiveModel = slot.into();
    active.deleted_at = ActiveValue::Set(Some(now));
    active.update(&txn).await?;
    txn.commit().await?;
    Ok(())
}

// ── Validaciones de referencias ────────────────────────────────────────────

/// Carga la asignación y exige que sea la del `course_subject` y esté activa.
async fn load_active_assignment(
    db: &impl ConnectionTrait,
    assignment_id: Uuid,
    course_subject_id: Uuid,
) -> Result<teacher_assignments::Model> {
    let assignment = teacher_assignments::Model::find_live_by_id(db, assignment_id).await?;
    if assignment.course_subject_id != course_subject_id {
        return Err(errors::validation_error(
            "teacher_assignment does not belong to the course subject",
        ));
    }
    if assignment.status != TeacherAssignmentStatus::Active {
        return Err(errors::business_conflict(
            "teacher_assignment_not_active",
            "The teacher assignment is not active",
        ));
    }
    Ok(assignment)
}

/// Exige que el lapso (si viene) pertenezca al año del curso.
async fn ensure_term_in_year(
    db: &impl ConnectionTrait,
    term_id: Option<Uuid>,
    school_year_id: Uuid,
) -> Result<()> {
    if let Some(term_id) = term_id {
        let term = academic_terms::Entity::find_by_id(term_id)
            .one(db)
            .await?
            .ok_or_else(|| errors::not_found_error("Academic term was not found"))?;
        if term.school_year_id != school_year_id {
            return Err(errors::validation_error(
                "term_id does not belong to the course's school year",
            ));
        }
    }
    Ok(())
}

/// Exige que el aula exista y no esté borrada.
async fn ensure_classroom_active(
    db: &impl ConnectionTrait,
    classroom_id: Uuid,
) -> Result<classrooms::Model> {
    let classroom = classrooms::Entity::find_by_id(classroom_id)
        .one(db)
        .await?
        .ok_or_else(|| errors::not_found_error("Classroom was not found"))?;
    if classroom.deleted_at.is_some() {
        return Err(errors::business_conflict(
            "classroom_not_active",
            "The classroom is not active",
        ));
    }
    Ok(classroom)
}

/// Bloquea las filas padre en orden fijo (curso → empleado → aula) para
/// serializar escrituras concurrentes que compartan alguno de esos recursos.
async fn lock_parents(
    db: &impl ConnectionTrait,
    course_id: Uuid,
    employee_id: Uuid,
    classroom_id: Option<Uuid>,
) -> Result<()> {
    courses::Entity::find_by_id(course_id)
        .lock_exclusive()
        .one(db)
        .await?;
    employees::Entity::find_by_id(employee_id)
        .lock_exclusive()
        .one(db)
        .await?;
    if let Some(classroom_id) = classroom_id {
        classrooms::Entity::find_by_id(classroom_id)
            .lock_exclusive()
            .one(db)
            .await?;
    }
    Ok(())
}

/// Comprueba la intersección de franjas y lapso contra los candidatos.
#[allow(clippy::too_many_arguments)]
fn ensure_no_overlap(
    candidates: &[Model],
    new_term_id: Option<Uuid>,
    new_start: NaiveTime,
    new_end: NaiveTime,
    course_id: Uuid,
    teacher_employee_id: Uuid,
    classroom_id: Option<Uuid>,
) -> Result<()> {
    for slot in candidates {
        if slot.starts_at >= new_end || slot.ends_at <= new_start {
            continue;
        }
        let term_overlaps =
            slot.term_id.is_none() || new_term_id.is_none() || slot.term_id == new_term_id;
        if !term_overlaps {
            continue;
        }
        if slot.course_id == course_id {
            return Err(errors::business_conflict(
                "course_schedule_conflict",
                "The course already has a class in this time slot",
            ));
        }
        if slot.teacher_employee_id == teacher_employee_id {
            return Err(errors::business_conflict(
                "teacher_schedule_conflict",
                "The teacher already has a class in this time slot",
            ));
        }
        if let (Some(existing_classroom), Some(classroom_id)) = (slot.classroom_id, classroom_id)
            && existing_classroom == classroom_id
        {
            return Err(errors::business_conflict(
                "classroom_schedule_conflict",
                "The classroom is already booked in this time slot",
            ));
        }
    }
    Ok(())
}

// ── Carga de relaciones para la respuesta ──────────────────────────────────

#[derive(Default)]
struct Relations {
    years: HashMap<Uuid, school_years::Model>,
    terms: HashMap<Uuid, academic_terms::Model>,
    courses: HashMap<Uuid, courses::Model>,
    levels: HashMap<Uuid, academic_levels::Model>,
    course_subjects: HashMap<Uuid, course_subjects::Model>,
    subjects: HashMap<Uuid, subjects::Model>,
    teacher_assignments: HashMap<Uuid, teacher_assignments::Model>,
    employees: HashMap<Uuid, employees::Model>,
    people: HashMap<Uuid, people::Model>,
    classrooms: HashMap<Uuid, classrooms::Model>,
}

impl Relations {
    async fn load(db: &impl ConnectionTrait, slots: &[Model]) -> Result<Self> {
        let year_ids = unique_ids(slots.iter().map(|slot| slot.school_year_id));
        let term_ids = unique_ids(slots.iter().filter_map(|slot| slot.term_id));
        let course_ids = unique_ids(slots.iter().map(|slot| slot.course_id));
        let course_subject_ids = unique_ids(slots.iter().map(|slot| slot.course_subject_id));
        let assignment_ids = unique_ids(slots.iter().map(|slot| slot.teacher_assignment_id));
        let classroom_ids = unique_ids(slots.iter().filter_map(|slot| slot.classroom_id));

        let mut relations = Self::default();
        if !year_ids.is_empty() {
            let rows = school_years::Entity::find()
                .filter(school_years::Column::Id.is_in(year_ids))
                .all(db)
                .await?;
            relations.years = rows.into_iter().map(|row| (row.id, row)).collect();
        }
        if !term_ids.is_empty() {
            let rows = academic_terms::Entity::find()
                .filter(academic_terms::Column::Id.is_in(term_ids))
                .all(db)
                .await?;
            relations.terms = rows.into_iter().map(|row| (row.id, row)).collect();
        }
        if !course_ids.is_empty() {
            let rows = courses::Entity::find()
                .filter(courses::Column::Id.is_in(course_ids))
                .all(db)
                .await?;
            let level_ids = unique_ids(rows.iter().map(|row| row.academic_level_id));
            if !level_ids.is_empty() {
                let levels = academic_levels::Entity::find()
                    .filter(academic_levels::Column::Id.is_in(level_ids))
                    .all(db)
                    .await?;
                relations.levels = levels.into_iter().map(|row| (row.id, row)).collect();
            }
            relations.courses = rows.into_iter().map(|row| (row.id, row)).collect();
        }
        if !course_subject_ids.is_empty() {
            let rows = course_subjects::Entity::find()
                .filter(course_subjects::Column::Id.is_in(course_subject_ids))
                .all(db)
                .await?;
            let subject_ids = unique_ids(rows.iter().map(|row| row.subject_id));
            if !subject_ids.is_empty() {
                let subjects = subjects::Entity::find()
                    .filter(subjects::Column::Id.is_in(subject_ids))
                    .all(db)
                    .await?;
                relations.subjects = subjects.into_iter().map(|row| (row.id, row)).collect();
            }
            relations.course_subjects = rows.into_iter().map(|row| (row.id, row)).collect();
        }
        if !assignment_ids.is_empty() {
            let rows = teacher_assignments::Entity::find()
                .filter(teacher_assignments::Column::Id.is_in(assignment_ids))
                .all(db)
                .await?;
            let employee_ids = unique_ids(rows.iter().map(|row| row.employee_id));
            if !employee_ids.is_empty() {
                let employees = employees::Entity::find()
                    .filter(employees::Column::Id.is_in(employee_ids))
                    .all(db)
                    .await?;
                let person_ids = unique_ids(employees.iter().map(|row| row.person_id));
                if !person_ids.is_empty() {
                    let people = people::Entity::find()
                        .filter(people::Column::Id.is_in(person_ids))
                        .all(db)
                        .await?;
                    relations.people = people.into_iter().map(|row| (row.id, row)).collect();
                }
                relations.employees = employees.into_iter().map(|row| (row.id, row)).collect();
            }
            relations.teacher_assignments = rows.into_iter().map(|row| (row.id, row)).collect();
        }
        if !classroom_ids.is_empty() {
            let rows = classrooms::Entity::find()
                .filter(classrooms::Column::Id.is_in(classroom_ids))
                .all(db)
                .await?;
            relations.classrooms = rows.into_iter().map(|row| (row.id, row)).collect();
        }
        Ok(relations)
    }

    fn response(&self, slot: &Model) -> ScheduleSlotResponse {
        let course_subject = self.course_subjects.get(&slot.course_subject_id);
        let teacher_assignment = self.teacher_assignments.get(&slot.teacher_assignment_id);
        let employee = teacher_assignment.and_then(|row| self.employees.get(&row.employee_id));
        let course = self.courses.get(&slot.course_id).map(|course| {
            EnrollmentCourseSummary::from_parts(
                course,
                self.levels
                    .get(&course.academic_level_id)
                    .map(|level| level.name.as_str()),
                self.years
                    .get(&course.school_year_id)
                    .map(|year| year.name.as_str()),
            )
        });
        ScheduleSlotResponse::from_parts(
            slot,
            SlotRelations {
                school_year: self.years.get(&slot.school_year_id),
                term: slot.term_id.and_then(|id| self.terms.get(&id)),
                course,
                course_subject,
                subject: course_subject.and_then(|row| self.subjects.get(&row.subject_id)),
                teacher_assignment,
                employee_person: employee.and_then(|row| self.people.get(&row.person_id)),
                classroom: slot.classroom_id.and_then(|id| self.classrooms.get(&id)),
            },
        )
    }
}

fn unique_ids(iter: impl Iterator<Item = Uuid>) -> Vec<Uuid> {
    iter.collect::<HashSet<_>>().into_iter().collect()
}
