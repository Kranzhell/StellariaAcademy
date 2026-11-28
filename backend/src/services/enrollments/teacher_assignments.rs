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
        course_subjects, courses, employees, people, subjects,
        teacher_assignments::{ActiveModel, Model},
    },
    services::audit::{self, AuditActor, action},
    services::enrollments::{
        CourseLookup, NewAssignment, PersonLookup, begin_txn, ensure_course_visible,
        ensure_teaching_employee, ensure_year_open, insert_assignment, load_course_any,
        load_course_summary, lock_school_year, map_teacher_assignment_unique,
        specialists::{ensure_specialist_available, ensure_specialty_subject_free},
    },
    views::{
        common::Page,
        enrollments::{
            CourseSubjectSummary, CreateTeacherAssignmentRequest, EmployeeSummary,
            ListTeacherAssignmentsQuery, TeacherAssignmentResponse, UpdateTeacherAssignmentRequest,
            parse_teacher_role, parse_teacher_status, teacher_role_to_str, teacher_status_to_str,
            workload_to_decimal,
        },
    },
};

/// Crea una asignación docente explícita.
///
/// Sobre una materia de especialidad con `role = primary` y `status = active`
/// aplica las reglas del modelo SAGAC: el docente no puede ser Docente Guía ni
/// especialista de otra materia del año (Regla B) y la materia admite un único
/// especialista por año (Regla C).
///
/// # Errors
///
/// `404` si la materia de curso, la materia o el empleado no existen;
/// `409 school_year_closed`; `409 employee_not_active` /
/// `employee_not_eligible_for_teaching`; `409 teacher_assignment_multiple_primary`
/// / `409 teacher_assignment_duplicate` / `409 teacher_already_assigned_in_year`
/// / `409 specialty_already_assigned_in_year`.
pub async fn create(
    ctx: &AppContext,
    req: &CreateTeacherAssignmentRequest,
    actor: &AuditActor,
) -> Result<TeacherAssignmentResponse> {
    let course_subject =
        course_subjects::Model::find_active_by_id(&ctx.db, req.course_subject_id).await?;
    let course = load_course_any(&ctx.db, course_subject.course_id).await?;
    ensure_year_open(&ctx.db, course.school_year_id).await?;
    let employee = ensure_teaching_employee(&ctx.db, req.employee_id).await?;
    let subject = subjects::Entity::find_by_id(course_subject.subject_id)
        .one(&ctx.db)
        .await?
        .ok_or_else(|| errors::not_found_error("Subject was not found"))?;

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
    let txn = begin_txn(ctx).await?;
    if subject.is_specialty
        && role == TeacherAssignmentRole::Primary
        && status == TeacherAssignmentStatus::Active
    {
        lock_school_year(&txn, course.school_year_id).await?;
        ensure_specialist_available(&txn, course.school_year_id, employee.id, subject.id).await?;
        ensure_specialty_subject_free(&txn, course.school_year_id, subject.id, employee.id).await?;
    }
    let assignment = insert_assignment(
        &txn,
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
    audit::record(
        &txn,
        actor,
        &audit::AuditEvent::new(
            "teacher_assignments",
            assignment.id,
            action::TEACHER_ASSIGNMENT_CREATED,
        )
        .after(assignment_snapshot(&assignment)),
    )
    .await?;
    txn.commit().await?;

    assignment_response(&ctx.db, &assignment, &course_subject, &course, &employee).await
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
        query.q.as_deref(),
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
    let subject_map: HashMap<Uuid, subjects::Model> =
        subjects.into_iter().map(|row| (row.id, row)).collect();
    let employee_map: HashMap<Uuid, employees::Model> =
        employees.into_iter().map(|row| (row.id, row)).collect();
    let person_lookup = PersonLookup::load(
        &ctx.db,
        employee_map.values().map(|employee| employee.person_id),
    )
    .await?;
    let course_lookup = CourseLookup::load(
        &ctx.db,
        course_subject_map
            .values()
            .map(|course_subject| course_subject.course_id),
    )
    .await?;

    Ok(Page::map(page, |row| {
        let course_subject = course_subject_map.get(&row.course_subject_id);
        let subject_name = course_subject.and_then(|course_subject| {
            subject_map
                .get(&course_subject.subject_id)
                .map(|subject| course_subject.display_name(subject))
        });
        let course_subject_summary = course_subject.map(|course_subject| {
            CourseSubjectSummary::from_parts(
                course_subject,
                subject_name.as_deref(),
                course_lookup.summary(course_subject.course_id),
            )
        });
        let employee_summary = employee_map.get(&row.employee_id).map(|employee| {
            EmployeeSummary::from_parts(employee, person_lookup.get(employee.person_id))
        });
        TeacherAssignmentResponse::from_parts(&row, course_subject_summary, employee_summary)
    }))
}

/// Devuelve una asignación viva por id. Con `visible` (docente) fuera del
/// alcance del curso de la materia responde `404`.
///
/// # Errors
///
/// `404` si no existe, está borrada o queda fuera del alcance docente.
pub async fn get(
    ctx: &AppContext,
    id: Uuid,
    visible: Option<&[Uuid]>,
) -> Result<TeacherAssignmentResponse> {
    let assignment = Model::find_live_by_id(&ctx.db, id).await?;
    let course_subject = course_subjects::Entity::find_by_id(assignment.course_subject_id)
        .one(&ctx.db)
        .await?;
    if let Some(course_subject) = course_subject.as_ref() {
        ensure_course_visible(course_subject.course_id, visible)?;
    }
    let employee = employees::Entity::find_by_id(assignment.employee_id)
        .one(&ctx.db)
        .await?;
    match (course_subject.as_ref(), employee.as_ref()) {
        (Some(course_subject), Some(employee)) => {
            let course = load_course_any(&ctx.db, course_subject.course_id).await?;
            assignment_response(&ctx.db, &assignment, course_subject, &course, employee).await
        }
        _ => Ok(TeacherAssignmentResponse::from_parts(
            &assignment,
            None,
            employee.as_ref().map(EmployeeSummary::from),
        )),
    }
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
    actor: &AuditActor,
) -> Result<TeacherAssignmentResponse> {
    let assignment = Model::find_live_by_id(&ctx.db, id).await?;
    let course_subject =
        course_subjects::Model::find_active_by_id(&ctx.db, assignment.course_subject_id).await?;
    let course = load_course_any(&ctx.db, course_subject.course_id).await?;
    ensure_year_open(&ctx.db, course.school_year_id).await?;

    let before = assignment_snapshot(&assignment);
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

    let txn = begin_txn(ctx).await?;
    let updated = active
        .update(&txn)
        .await
        .map_err(map_teacher_assignment_unique)?;
    audit::record(
        &txn,
        actor,
        &audit::AuditEvent::new(
            "teacher_assignments",
            updated.id,
            action::TEACHER_ASSIGNMENT_UPDATED,
        )
        .before(before)
        .after(assignment_snapshot(&updated)),
    )
    .await?;
    txn.commit().await?;
    let employee = employees::Entity::find_by_id(updated.employee_id)
        .one(&ctx.db)
        .await?;
    match employee.as_ref() {
        Some(employee) => {
            assignment_response(&ctx.db, &updated, &course_subject, &course, employee).await
        }
        None => Ok(TeacherAssignmentResponse::from_parts(
            &updated,
            Some(CourseSubjectSummary::from_parts(
                &course_subject,
                subject_name(&ctx.db, &course_subject).await.as_deref(),
                Some(load_course_summary(&ctx.db, &course).await?),
            )),
            None,
        )),
    }
}

/// Aplica soft-delete a una asignación viva.
///
/// # Errors
///
/// `404` si no existe; `409 school_year_closed`.
pub async fn delete(ctx: &AppContext, id: Uuid, actor: &AuditActor) -> Result<()> {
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

    let before = assignment_snapshot(&assignment);
    let mut active: ActiveModel = assignment.into();
    active.deleted_at = ActiveValue::Set(Some(chrono::Utc::now().into()));

    let txn = begin_txn(ctx).await?;
    let deleted = active.update(&txn).await?;
    audit::record(
        &txn,
        actor,
        &audit::AuditEvent::new(
            "teacher_assignments",
            deleted.id,
            action::TEACHER_ASSIGNMENT_DELETED,
        )
        .before(before)
        .after(assignment_snapshot(&deleted)),
    )
    .await?;
    txn.commit().await?;
    Ok(())
}

/// Snapshot estable de una asignación para `before_data`/`after_data`.
fn assignment_snapshot(model: &Model) -> serde_json::Value {
    serde_json::json!({
        "course_subject_id": model.course_subject_id,
        "employee_id": model.employee_id,
        "role": teacher_role_to_str(model.role),
        "status": teacher_status_to_str(model.status),
        "valid_from": model.valid_from,
        "valid_until": model.valid_until,
        "workload_percentage": model.workload_percentage,
        "deleted_at": model.deleted_at,
    })
}

/// Carga el nombre visible de la materia de curso, si sigue existiendo.
async fn subject_name(
    db: &impl ConnectionTrait,
    course_subject: &course_subjects::Model,
) -> Option<String> {
    subjects::Entity::find_by_id(course_subject.subject_id)
        .one(db)
        .await
        .ok()
        .flatten()
        .map(|subject| course_subject.display_name(&subject))
}

/// Arma la respuesta de una asignación con materia, curso y docente legibles.
///
/// # Errors
///
/// Cuando falla la consulta del curso o de la persona del docente.
async fn assignment_response(
    db: &impl ConnectionTrait,
    assignment: &Model,
    course_subject: &course_subjects::Model,
    course: &courses::Model,
    employee: &employees::Model,
) -> Result<TeacherAssignmentResponse> {
    let subject_name = subject_name(db, course_subject).await;
    let course_summary = load_course_summary(db, course).await?;
    let person = people::Entity::find_by_id(employee.person_id)
        .one(db)
        .await?;
    Ok(TeacherAssignmentResponse::from_parts(
        assignment,
        Some(CourseSubjectSummary::from_parts(
            course_subject,
            subject_name.as_deref(),
            Some(course_summary),
        )),
        Some(EmployeeSummary::from_parts(employee, person.as_ref())),
    ))
}
