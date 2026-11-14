//! Casos de uso de matrículas: asignaciones docentes.
//!
//! Toda asignación es explícita. La auto-asignación del Docente de Aula vive en
//! los servicios de `courses` y `course_subjects`; aquí solo se validan las
//! invariantes de empleado activo y apto, fechas, carga y unicidad.

use std::collections::HashMap;

use loco_rs::prelude::*;
use sea_orm::{
    ActiveModelTrait, ActiveValue, ConnectionTrait, EntityTrait, QueryFilter,
    entity::prelude::DateTimeWithTimeZone,
};
use uuid::Uuid;

use crate::{
    errors,
    models::{
        _entities::sea_orm_active_enums::{TeacherAssignmentRole, TeacherAssignmentStatus},
        course_subjects, courses, employees, subjects,
        teacher_assignments::{ActiveModel, Model},
    },
    services::enrollments::{
        NewAssignment, ensure_teaching_employee, ensure_year_open, insert_assignment,
        load_course_any, map_teacher_assignment_unique,
    },
    views::{
        common::Page,
        enrollments::{
            CreateTeacherAssignmentRequest, ListTeacherAssignmentsQuery, TeacherAssignmentResponse,
            UpdateTeacherAssignmentRequest, parse_teacher_role, parse_teacher_status,
            workload_to_decimal,
        },
    },
};

/// Crea una asignación docente explícita.
///
/// # Errors
///
/// `404` si la materia de curso o el empleado no existen;
/// `409 school_year_closed`; `409 employee_not_active` /
/// `employee_not_eligible_for_teaching`; `409 teacher_assignment_multiple_primary`
/// / `409 teacher_assignment_duplicate`.
pub async fn create(
    ctx: &AppContext,
    req: &CreateTeacherAssignmentRequest,
) -> Result<TeacherAssignmentResponse> {
    let course_subject =
        course_subjects::Model::find_active_by_id(&ctx.db, req.course_subject_id).await?;
    let course = load_course_any(&ctx.db, course_subject.course_id).await?;
    ensure_year_open(&ctx.db, course.school_year_id).await?;
    let employee = ensure_teaching_employee(&ctx.db, req.employee_id).await?;

    let role = req
        .role
        .as_deref()
        .map(parse_teacher_role)
        .transpose()
        .map_err(errors::validation_error)?
        .unwrap_or(TeacherAssignmentRole::Primary);
    let status = req
        .status
        .as_deref()
        .map(parse_teacher_status)
        .transpose()
        .map_err(errors::validation_error)?
        .unwrap_or(TeacherAssignmentStatus::Active);
    let workload = workload_to_decimal(req.workload_percentage.unwrap_or(100.0))
        .map_err(errors::validation_error)?;

    let now: DateTimeWithTimeZone = chrono::Utc::now().into();
    let today = chrono::Local::now().date_naive();
    let assignment = insert_assignment(
        &ctx.db,
        NewAssignment {
            course_subject_id: course_subject.id,
            employee_id: employee.id,
            role,
            status,
            valid_from: Some(req.valid_from.unwrap_or(today)),
            valid_until: req.valid_until,
            workload_percentage: workload,
            now,
        },
    )
    .await?;

    Ok(TeacherAssignmentResponse::from_parts(
        &assignment,
        Some(&course_subject),
        subject_name(&ctx.db, course_subject.subject_id)
            .await
            .as_deref(),
        Some(&employee),
    ))
}

/// Lista asignaciones vivas paginadas, con filtros por materia de curso y
/// empleado.
pub async fn list(
    ctx: &AppContext,
    query: &ListTeacherAssignmentsQuery,
) -> Result<Page<TeacherAssignmentResponse>> {
    let page = Model::paginate_live(
        &ctx.db,
        &query.pagination,
        query.course_subject_id,
        query.employee_id,
    )
    .await?;

    let course_subject_ids: Vec<Uuid> = page.page.iter().map(|row| row.course_subject_id).collect();
    let employee_ids: Vec<Uuid> = page.page.iter().map(|row| row.employee_id).collect();

    let course_subjects = course_subjects::Entity::find()
        .filter(course_subjects::Column::Id.is_in(course_subject_ids))
        .all(&ctx.db)
        .await?;
    let subject_ids: Vec<Uuid> = course_subjects.iter().map(|row| row.subject_id).collect();
    let subjects = subjects::Entity::find()
        .filter(subjects::Column::Id.is_in(subject_ids))
        .all(&ctx.db)
        .await?;
    let employees = employees::Entity::find()
        .filter(employees::Column::Id.is_in(employee_ids))
        .all(&ctx.db)
        .await?;

    let course_subject_map: HashMap<Uuid, course_subjects::Model> = course_subjects
        .into_iter()
        .map(|row| (row.id, row))
        .collect();
    let subject_map: HashMap<Uuid, String> =
        subjects.into_iter().map(|row| (row.id, row.name)).collect();
    let employee_map: HashMap<Uuid, employees::Model> =
        employees.into_iter().map(|row| (row.id, row)).collect();

    Ok(Page::map(page, |row| {
        let course_subject = course_subject_map.get(&row.course_subject_id);
        let subject_name = course_subject
            .and_then(|course_subject| subject_map.get(&course_subject.subject_id))
            .map(String::as_str);
        TeacherAssignmentResponse::from_parts(
            &row,
            course_subject,
            subject_name,
            employee_map.get(&row.employee_id),
        )
    }))
}

/// Devuelve una asignación viva por id.
///
/// # Errors
///
/// `404` si no existe o está borrada.
pub async fn get(ctx: &AppContext, id: Uuid) -> Result<TeacherAssignmentResponse> {
    let assignment = Model::find_live_by_id(&ctx.db, id).await?;
    let course_subject = course_subjects::Entity::find_by_id(assignment.course_subject_id)
        .one(&ctx.db)
        .await?;
    let subject_name = match course_subject.as_ref() {
        Some(course_subject) => subject_name(&ctx.db, course_subject.subject_id).await,
        None => None,
    };
    let employee = employees::Entity::find_by_id(assignment.employee_id)
        .one(&ctx.db)
        .await?;
    Ok(TeacherAssignmentResponse::from_parts(
        &assignment,
        course_subject.as_ref(),
        subject_name.as_deref(),
        employee.as_ref(),
    ))
}

/// Edita una asignación viva. Pasar a `inactive` fija `valid_until = hoy`
/// cuando no se envía una fecha.
///
/// # Errors
///
/// `404` si no existe; `409 school_year_closed`; `409 teacher_assignment_*`.
pub async fn update(
    ctx: &AppContext,
    id: Uuid,
    req: &UpdateTeacherAssignmentRequest,
) -> Result<TeacherAssignmentResponse> {
    let assignment = Model::find_live_by_id(&ctx.db, id).await?;
    let course_subject =
        course_subjects::Model::find_active_by_id(&ctx.db, assignment.course_subject_id).await?;
    let course = load_course_any(&ctx.db, course_subject.course_id).await?;
    ensure_year_open(&ctx.db, course.school_year_id).await?;

    let today = chrono::Local::now().date_naive();
    let mut active: ActiveModel = assignment.into();
    if let Some(role) = req.role.as_deref() {
        active.role = ActiveValue::Set(parse_teacher_role(role).map_err(errors::validation_error)?);
    }
    if let Some(status) = req.status.as_deref() {
        let status = parse_teacher_status(status).map_err(errors::validation_error)?;
        active.status = ActiveValue::Set(status);
        if status == TeacherAssignmentStatus::Inactive && req.valid_until.is_none() {
            active.valid_until = ActiveValue::Set(Some(today));
        }
    }
    if let Some(valid_from) = req.valid_from {
        active.valid_from = ActiveValue::Set(Some(valid_from));
    }
    if let Some(valid_until) = req.valid_until {
        active.valid_until = ActiveValue::Set(Some(valid_until));
    }
    if let Some(workload) = req.workload_percentage {
        active.workload_percentage =
            ActiveValue::Set(workload_to_decimal(workload).map_err(errors::validation_error)?);
    }

    let updated = active
        .update(&ctx.db)
        .await
        .map_err(map_teacher_assignment_unique)?;
    let subject_name = subject_name(&ctx.db, course_subject.subject_id).await;
    let employee = employees::Entity::find_by_id(updated.employee_id)
        .one(&ctx.db)
        .await?;
    Ok(TeacherAssignmentResponse::from_parts(
        &updated,
        Some(&course_subject),
        subject_name.as_deref(),
        employee.as_ref(),
    ))
}

/// Aplica soft-delete a una asignación viva.
///
/// # Errors
///
/// `404` si no existe; `409 school_year_closed`.
pub async fn delete(ctx: &AppContext, id: Uuid) -> Result<()> {
    let assignment = Model::find_live_by_id(&ctx.db, id).await?;
    let course_subject = course_subjects::Entity::find_by_id(assignment.course_subject_id)
        .one(&ctx.db)
        .await?
        .ok_or_else(|| errors::not_found_error("Course subject was not found"))?;
    let course = courses::Entity::find_by_id(course_subject.course_id)
        .one(&ctx.db)
        .await?
        .ok_or_else(|| errors::not_found_error("Course was not found"))?;
    ensure_year_open(&ctx.db, course.school_year_id).await?;

    let mut active: ActiveModel = assignment.into();
    active.deleted_at = ActiveValue::Set(Some(chrono::Utc::now().into()));
    active.update(&ctx.db).await?;
    Ok(())
}

/// Carga el nombre de una materia, si sigue existiendo.
async fn subject_name(db: &impl ConnectionTrait, subject_id: Uuid) -> Option<String> {
    subjects::Entity::find_by_id(subject_id)
        .one(db)
        .await
        .ok()
        .flatten()
        .map(|subject| subject.name)
}
