use axum::{
    Json,
    extract::{Path, Query, State},
    http::StatusCode,
};
use uuid::Uuid;

use crate::core::authz::{
    EmployeeManage, EmployeeRead, GuardianManage, GuardianRead, PersonManage, PersonRead,
    RequirePermission, StudentManage, StudentRead,
};
use crate::core::errors::AppError;
use crate::core::pagination::Page;
use crate::core::state::AppState;
use crate::modules::directory::dto::*;
use crate::modules::directory::services;

// ── Personas ──────────────────────────────────────────────────────────

pub async fn create_person(
    State(state): State<AppState>,
    _: RequirePermission<PersonManage>,
    Json(input): Json<PersonInput>,
) -> Result<(StatusCode, Json<PersonResponse>), AppError> {
    let response = services::create_person(&state, input).await?;
    Ok((StatusCode::CREATED, Json(response)))
}

pub async fn list_people(
    State(state): State<AppState>,
    _: RequirePermission<PersonRead>,
    Query(query): Query<ListPeopleQuery>,
) -> Result<Json<Page<PersonResponse>>, AppError> {
    Ok(Json(services::list_people(&state, query).await?))
}

pub async fn get_person(
    State(state): State<AppState>,
    _: RequirePermission<PersonRead>,
    Path(id): Path<Uuid>,
) -> Result<Json<PersonResponse>, AppError> {
    Ok(Json(services::get_person(&state, id).await?))
}

pub async fn delete_person(
    State(state): State<AppState>,
    _: RequirePermission<PersonManage>,
    Path(id): Path<Uuid>,
) -> Result<StatusCode, AppError> {
    services::delete_person(&state, id).await?;
    Ok(StatusCode::NO_CONTENT)
}

pub async fn update_person(
    State(state): State<AppState>,
    _: RequirePermission<PersonManage>,
    Path(id): Path<Uuid>,
    Json(req): Json<UpdatePersonRequest>,
) -> Result<Json<PersonResponse>, AppError> {
    Ok(Json(services::update_person(&state, id, req).await?))
}

// ── Empleados ─────────────────────────────────────────────────────────

pub async fn create_employee(
    State(state): State<AppState>,
    _: RequirePermission<EmployeeManage>,
    Json(req): Json<CreateEmployeeRequest>,
) -> Result<(StatusCode, Json<EmployeeResponse>), AppError> {
    let response = services::create_employee(&state, req).await?;
    Ok((StatusCode::CREATED, Json(response)))
}

pub async fn list_employees(
    State(state): State<AppState>,
    _: RequirePermission<EmployeeRead>,
    Query(query): Query<ListEmployeesQuery>,
) -> Result<Json<Page<EmployeeResponse>>, AppError> {
    Ok(Json(services::list_employees(&state, query).await?))
}

pub async fn get_employee(
    State(state): State<AppState>,
    _: RequirePermission<EmployeeRead>,
    Path(id): Path<Uuid>,
) -> Result<Json<EmployeeResponse>, AppError> {
    Ok(Json(services::get_employee(&state, id).await?))
}

pub async fn delete_employee(
    State(state): State<AppState>,
    _: RequirePermission<EmployeeManage>,
    Path(id): Path<Uuid>,
) -> Result<StatusCode, AppError> {
    services::delete_employee(&state, id).await?;
    Ok(StatusCode::NO_CONTENT)
}

pub async fn update_employee(
    State(state): State<AppState>,
    _: RequirePermission<EmployeeManage>,
    Path(id): Path<Uuid>,
    Json(req): Json<UpdateEmployeeRequest>,
) -> Result<Json<EmployeeResponse>, AppError> {
    Ok(Json(services::update_employee(&state, id, req).await?))
}

// ── Estudiantes ───────────────────────────────────────────────────────

pub async fn create_student(
    State(state): State<AppState>,
    _: RequirePermission<StudentManage>,
    Json(req): Json<CreateStudentRequest>,
) -> Result<(StatusCode, Json<StudentResponse>), AppError> {
    let response = services::create_student(&state, req).await?;
    Ok((StatusCode::CREATED, Json(response)))
}

pub async fn list_students(
    State(state): State<AppState>,
    _: RequirePermission<StudentRead>,
    Query(query): Query<ListStudentsQuery>,
) -> Result<Json<Page<StudentResponse>>, AppError> {
    Ok(Json(services::list_students(&state, query).await?))
}

pub async fn get_student(
    State(state): State<AppState>,
    _: RequirePermission<StudentRead>,
    Path(id): Path<Uuid>,
) -> Result<Json<StudentResponse>, AppError> {
    Ok(Json(services::get_student(&state, id).await?))
}

pub async fn delete_student(
    State(state): State<AppState>,
    _: RequirePermission<StudentManage>,
    Path(id): Path<Uuid>,
) -> Result<StatusCode, AppError> {
    services::delete_student(&state, id).await?;
    Ok(StatusCode::NO_CONTENT)
}

pub async fn update_student(
    State(state): State<AppState>,
    _: RequirePermission<StudentManage>,
    Path(id): Path<Uuid>,
    Json(req): Json<UpdateStudentRequest>,
) -> Result<Json<StudentResponse>, AppError> {
    Ok(Json(services::update_student(&state, id, req).await?))
}

// ── Representantes ────────────────────────────────────────────────────

pub async fn create_guardian(
    State(state): State<AppState>,
    _: RequirePermission<GuardianManage>,
    Json(req): Json<CreateGuardianRequest>,
) -> Result<(StatusCode, Json<GuardianResponse>), AppError> {
    let response = services::create_guardian(&state, req).await?;
    Ok((StatusCode::CREATED, Json(response)))
}

pub async fn list_guardians(
    State(state): State<AppState>,
    _: RequirePermission<GuardianRead>,
    Query(query): Query<ListGuardiansQuery>,
) -> Result<Json<Page<GuardianResponse>>, AppError> {
    Ok(Json(services::list_guardians(&state, query).await?))
}

pub async fn get_guardian(
    State(state): State<AppState>,
    _: RequirePermission<GuardianRead>,
    Path(id): Path<Uuid>,
) -> Result<Json<GuardianResponse>, AppError> {
    Ok(Json(services::get_guardian(&state, id).await?))
}

pub async fn delete_guardian(
    State(state): State<AppState>,
    _: RequirePermission<GuardianManage>,
    Path(id): Path<Uuid>,
) -> Result<StatusCode, AppError> {
    services::delete_guardian(&state, id).await?;
    Ok(StatusCode::NO_CONTENT)
}

pub async fn update_guardian(
    State(state): State<AppState>,
    _: RequirePermission<GuardianManage>,
    Path(id): Path<Uuid>,
    Json(req): Json<UpdateGuardianRequest>,
) -> Result<Json<GuardianResponse>, AppError> {
    Ok(Json(services::update_guardian(&state, id, req).await?))
}

// ── Relación estudiante-representante ─────────────────────────────────

pub async fn link_guardian(
    State(state): State<AppState>,
    _: RequirePermission<GuardianManage>,
    Path(student_id): Path<Uuid>,
    Json(req): Json<LinkGuardianRequest>,
) -> Result<(StatusCode, Json<StudentGuardianResponse>), AppError> {
    let response = services::link_guardian_to_student(&state, student_id, req).await?;
    Ok((StatusCode::CREATED, Json(response)))
}

pub async fn list_student_guardians(
    State(state): State<AppState>,
    _: RequirePermission<GuardianRead>,
    Path(student_id): Path<Uuid>,
    Query(query): Query<ListStudentGuardiansQuery>,
) -> Result<Json<Page<StudentGuardianResponse>>, AppError> {
    Ok(Json(
        services::list_guardians_for_student(&state, student_id, query).await?,
    ))
}

pub async fn unlink_guardian(
    State(state): State<AppState>,
    _: RequirePermission<GuardianManage>,
    Path((student_id, guardian_id)): Path<(Uuid, Uuid)>,
) -> Result<StatusCode, AppError> {
    services::unlink_guardian_from_student(&state, student_id, guardian_id).await?;
    Ok(StatusCode::NO_CONTENT)
}
