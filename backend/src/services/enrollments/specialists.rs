//! Modelo SAGAC: especialista del año y exclusividad docente.
//!
//! El "especialista del año" no tiene tabla propia: es la vista de las
//! asignaciones `primary` activas de un empleado sobre las materias de
//! especialidad de todos los cursos del año escolar. Sobre esa vista se aplican
//! las reglas de exclusividad:
//!
//! - **Regla A** — un docente no puede ser Docente Guía de más de un curso
//!   activo del año, ni serlo si ya imparte una especialidad en ese año.
//! - **Regla B** — un especialista imparte una sola materia de especialidad en
//!   el año y no puede ser Docente Guía de ningún curso del año.
//! - **Regla C** — una materia de especialidad tiene un único especialista
//!   titular (`primary` activo) por año.
//!
//! La validación es transaccional: el llamador bloquea el año con
//! `lock_school_year` antes de leer o escribir, de modo que dos escrituras
//! concurrentes no puedan saltarse las reglas (no hay índice único posible sin
//! migración).

use std::collections::HashMap;

use chrono::NaiveDate;
use loco_rs::prelude::*;
use sea_orm::{ConnectionTrait, EntityTrait, QueryFilter, entity::prelude::DateTimeWithTimeZone};
use uuid::Uuid;

use crate::{
    errors,
    models::{
        _entities::sea_orm_active_enums::AcademicStage, academic_levels, course_subjects, courses,
        subjects, teacher_assignments,
    },
    services::enrollments::insert_primary_assignment,
};

/// Materia de curso de un año con su materia, su curso y la etapa del nivel.
pub(crate) struct YearCourseSubject {
    pub course_subject: course_subjects::Model,
    pub subject: subjects::Model,
    pub course: courses::Model,
    pub stage: AcademicStage,
}

/// Carga los cursos activos de un año con la etapa de su nivel.
///
/// # Errors
///
/// Cuando falla alguna consulta.
pub(crate) async fn year_courses_with_stage(
    db: &impl ConnectionTrait,
    school_year_id: Uuid,
) -> Result<Vec<(courses::Model, AcademicStage)>> {
    let courses = courses::Model::list_active_for_year(db, school_year_id).await?;
    let stages = level_stages(db, courses.iter().map(|course| course.academic_level_id)).await?;
    Ok(courses
        .into_iter()
        .filter_map(|course| {
            let stage = stages.get(&course.academic_level_id)?;
            Some((course, *stage))
        })
        .collect())
}

/// Carga las materias activas de todos los cursos activos de un año.
///
/// # Errors
///
/// Cuando falla alguna consulta.
pub(crate) async fn year_course_subjects(
    db: &impl ConnectionTrait,
    school_year_id: Uuid,
) -> Result<Vec<YearCourseSubject>> {
    let rows = course_subjects::Model::list_active_for_school_year(db, school_year_id).await?;
    if rows.is_empty() {
        return Ok(Vec::new());
    }
    let subject_ids: Vec<Uuid> = rows
        .iter()
        .map(|(course_subject, _)| course_subject.subject_id)
        .collect();
    let subjects = subjects::Entity::find()
        .filter(subjects::Column::Id.is_in(subject_ids))
        .all(db)
        .await?;
    let subject_map: HashMap<Uuid, subjects::Model> =
        subjects.into_iter().map(|subject| (subject.id, subject)).collect();
    let stages = level_stages(
        db,
        rows.iter()
            .filter_map(|(_, course)| course.as_ref().map(|course| course.academic_level_id)),
    )
    .await?;
    Ok(rows
        .into_iter()
        .filter_map(|(course_subject, course)| {
            let subject = subject_map.get(&course_subject.subject_id)?.clone();
            let course = course?;
            let stage = stages.get(&course.academic_level_id)?;
            Some(YearCourseSubject {
                course_subject,
                subject,
                course,
                stage: *stage,
            })
        })
        .collect())
}

/// Devuelve el especialista activo del año para una materia, si existe.
///
/// # Errors
///
/// Cuando falla alguna consulta.
pub(crate) async fn year_specialist_for_subject(
    db: &impl ConnectionTrait,
    school_year_id: Uuid,
    subject_id: Uuid,
) -> Result<Option<Uuid>> {
    let course_subject_ids: Vec<Uuid> = year_course_subjects(db, school_year_id)
        .await?
        .into_iter()
        .filter(|row| row.subject.id == subject_id)
        .map(|row| row.course_subject.id)
        .collect();
    let assignments =
        teacher_assignments::Model::list_active_primary_in_courses(db, &course_subject_ids).await?;
    Ok(assignments.first().map(|assignment| assignment.employee_id))
}

/// Regla A: el Docente Guía no puede repetir curso en el año ni ser
/// especialista en el mismo año.
///
/// # Errors
///
/// `409 teacher_already_assigned_in_year` si ya tiene una dedicación exclusiva.
pub(crate) async fn ensure_homeroom_available(
    db: &impl ConnectionTrait,
    school_year_id: Uuid,
    employee_id: Uuid,
    excluded_course_id: Option<Uuid>,
) -> Result<()> {
    let homerooms = courses::Model::list_active_homeroom_for_employee(
        db,
        school_year_id,
        employee_id,
        excluded_course_id,
    )
    .await?;
    if !homerooms.is_empty() {
        return Err(errors::teacher_already_assigned_in_year());
    }
    if employee_has_active_specialty(db, school_year_id, employee_id, None).await? {
        return Err(errors::teacher_already_assigned_in_year());
    }
    Ok(())
}

/// Regla B: el especialista no puede ser Docente Guía ni especialista de otra
/// materia de especialidad en el año.
///
/// # Errors
///
/// `409 teacher_already_assigned_in_year` si ya tiene una dedicación exclusiva.
pub(crate) async fn ensure_specialist_available(
    db: &impl ConnectionTrait,
    school_year_id: Uuid,
    employee_id: Uuid,
    subject_id: Uuid,
) -> Result<()> {
    let homerooms =
        courses::Model::list_active_homeroom_for_employee(db, school_year_id, employee_id, None)
            .await?;
    if !homerooms.is_empty() {
        return Err(errors::teacher_already_assigned_in_year());
    }
    if employee_has_active_specialty(db, school_year_id, employee_id, Some(subject_id)).await? {
        return Err(errors::teacher_already_assigned_in_year());
    }
    Ok(())
}

/// Regla C: una materia de especialidad admite un único especialista por año.
///
/// `employee_id` permite reasignar la misma materia al mismo docente de forma
/// idempotente.
///
/// # Errors
///
/// `409 specialty_already_assigned_in_year` si otro docente ya la imparte.
pub(crate) async fn ensure_specialty_subject_free(
    db: &impl ConnectionTrait,
    school_year_id: Uuid,
    subject_id: Uuid,
    employee_id: Uuid,
) -> Result<()> {
    if let Some(existing) = year_specialist_for_subject(db, school_year_id, subject_id).await?
        && existing != employee_id
    {
        return Err(errors::specialty_already_assigned_in_year());
    }
    Ok(())
}

/// Auto-asigna el especialista vigente del año a una materia de curso.
///
/// No hace nada para materias regulares ni cuando la materia ya tiene titular.
///
/// # Errors
///
/// Cuando falla alguna consulta o la inserción.
pub(crate) async fn ensure_year_specialist_assignment(
    db: &impl ConnectionTrait,
    course_subject_id: Uuid,
    subject: &subjects::Model,
    school_year_id: Uuid,
    today: NaiveDate,
    now: DateTimeWithTimeZone,
) -> Result<()> {
    if !subject.is_specialty {
        return Ok(());
    }
    if teacher_assignments::Model::has_active_primary(db, course_subject_id).await? {
        return Ok(());
    }
    if let Some(employee_id) = year_specialist_for_subject(db, school_year_id, subject.id).await? {
        insert_primary_assignment(db, course_subject_id, employee_id, today, now).await?;
    }
    Ok(())
}

/// Auto-asigna los especialistas vigentes del año a las materias de
/// especialidad de un curso (usado al crear un curso nuevo).
///
/// # Errors
///
/// Cuando falla alguna consulta o la inserción.
pub(crate) async fn ensure_year_specialists_for_course(
    db: &impl ConnectionTrait,
    course_id: Uuid,
    school_year_id: Uuid,
    today: NaiveDate,
    now: DateTimeWithTimeZone,
) -> Result<()> {
    for (course_subject, subject) in
        course_subjects::Model::list_active_for_course(db, course_id).await?
    {
        ensure_year_specialist_assignment(
            db,
            course_subject.id,
            &subject,
            school_year_id,
            today,
            now,
        )
        .await?;
    }
    Ok(())
}

/// Indica si el empleado imparte alguna materia de especialidad en el año.
///
/// `excluded_subject_id` permite ignorar la materia que se está reasignando.
async fn employee_has_active_specialty(
    db: &impl ConnectionTrait,
    school_year_id: Uuid,
    employee_id: Uuid,
    excluded_subject_id: Option<Uuid>,
) -> Result<bool> {
    let course_subject_ids: Vec<Uuid> = year_course_subjects(db, school_year_id)
        .await?
        .into_iter()
        .filter(|row| row.subject.is_specialty && Some(row.subject.id) != excluded_subject_id)
        .map(|row| row.course_subject.id)
        .collect();
    let assignments =
        teacher_assignments::Model::list_active_primary_for_employee_in_course_subjects(
            db,
            employee_id,
            &course_subject_ids,
        )
        .await?;
    Ok(!assignments.is_empty())
}

/// Precarga la etapa de un conjunto de niveles académicos.
async fn level_stages(
    db: &impl ConnectionTrait,
    level_ids: impl Iterator<Item = Uuid>,
) -> Result<HashMap<Uuid, AcademicStage>> {
    let level_ids: Vec<Uuid> = level_ids.collect::<std::collections::HashSet<_>>().into_iter().collect();
    if level_ids.is_empty() {
        return Ok(HashMap::new());
    }
    let levels = academic_levels::Entity::find()
        .filter(academic_levels::Column::Id.is_in(level_ids))
        .all(db)
        .await?;
    Ok(levels
        .into_iter()
        .map(|level| (level.id, level.stage))
        .collect())
}
