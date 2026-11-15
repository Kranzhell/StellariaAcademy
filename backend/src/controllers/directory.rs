//! Controladores del directorio: HTTP fino.
//!
//! Extracción, validación de forma, invocación al servicio de dominio y mapeo
//! de respuesta. Permisos: `*Read` para lectura y `*Manage` para escritura.

use axum::extract::{Path, Query};
use axum::http::StatusCode;
use loco_rs::{model::query::PaginationQuery, prelude::*};
use uuid::Uuid;

use crate::{
    core::authz::{
        EmployeeManage, EmployeeRead, GuardianManage, GuardianRead, PersonManage, PersonRead,
        RequirePermission, StudentManage, StudentRead,
    },
    errors,
    services::directory::{employees, guardians, links, people, students},
    views::directory::{
        CreateEmployeeRequest, CreateGuardianRequest, CreateStudentRequest, LinkGuardianRequest,
        ListEmployeesQuery, PersonInput, UpdateEmployeeRequest, UpdateGuardianRequest,
        UpdatePersonRequest, UpdateStudentRequest,
    },
};

// ── Personas ───────────────────────────────────────────────────────────────

#[debug_handler]
async fn create_person(
    State(ctx): State<AppContext>,
    _: RequirePermission<PersonManage>,
    Json(input): Json<PersonInput>,
) -> Result<Response> {
    input.validate().map_err(errors::validation_error)?;
    format::render()
        .status(StatusCode::CREATED)
        .json(people::create(&ctx, &input).await?)
}

#[debug_handler]
async fn list_people(
    State(ctx): State<AppContext>,
    Query(pagination): Query<PaginationQuery>,
    _: RequirePermission<PersonRead>,
) -> Result<Response> {
    format::json(people::list(&ctx, &pagination).await?)
}

#[debug_handler]
async fn get_person(
    State(ctx): State<AppContext>,
    Path(id): Path<Uuid>,
    _: RequirePermission<PersonRead>,
) -> Result<Response> {
    format::json(people::get(&ctx, id).await?)
}

/// Perfiles activos que cuelgan de la persona (empleado/estudiante/
/// representante). Mismo permiso que `GET /people/{id}`.
#[debug_handler]
async fn get_person_profiles(
    State(ctx): State<AppContext>,
    Path(id): Path<Uuid>,
    _: RequirePermission<PersonRead>,
) -> Result<Response> {
    format::json(people::profiles(&ctx, id).await?)
}

#[debug_handler]
async fn update_person(
    State(ctx): State<AppContext>,
    Path(id): Path<Uuid>,
    _: RequirePermission<PersonManage>,
    Json(req): Json<UpdatePersonRequest>,
) -> Result<Response> {
    req.validate().map_err(errors::validation_error)?;
    format::json(people::update(&ctx, id, &req).await?)
}

#[debug_handler]
async fn delete_person(
    State(ctx): State<AppContext>,
    Path(id): Path<Uuid>,
    _: RequirePermission<PersonManage>,
) -> Result<Response> {
    people::delete(&ctx, id).await?;
    format::render().status(StatusCode::NO_CONTENT).empty()
}

// ── Empleados ──────────────────────────────────────────────────────────────

#[debug_handler]
async fn create_employee(
    State(ctx): State<AppContext>,
    _: RequirePermission<EmployeeManage>,
    Json(req): Json<CreateEmployeeRequest>,
) -> Result<Response> {
    req.validate().map_err(errors::validation_error)?;
    format::render()
        .status(StatusCode::CREATED)
        .json(employees::create(&ctx, &req).await?)
}

#[debug_handler]
async fn list_employees(
    State(ctx): State<AppContext>,
    Query(query): Query<ListEmployeesQuery>,
    _: RequirePermission<EmployeeRead>,
) -> Result<Response> {
    format::json(employees::list(&ctx, &query).await?)
}

#[debug_handler]
async fn get_employee(
    State(ctx): State<AppContext>,
    Path(id): Path<Uuid>,
    _: RequirePermission<EmployeeRead>,
) -> Result<Response> {
    format::json(employees::get(&ctx, id).await?)
}

#[debug_handler]
async fn update_employee(
    State(ctx): State<AppContext>,
    Path(id): Path<Uuid>,
    _: RequirePermission<EmployeeManage>,
    Json(req): Json<UpdateEmployeeRequest>,
) -> Result<Response> {
    req.validate().map_err(errors::validation_error)?;
    format::json(employees::update(&ctx, id, &req).await?)
}

#[debug_handler]
async fn delete_employee(
    State(ctx): State<AppContext>,
    Path(id): Path<Uuid>,
    _: RequirePermission<EmployeeManage>,
) -> Result<Response> {
    employees::delete(&ctx, id).await?;
    format::render().status(StatusCode::NO_CONTENT).empty()
}

// ── Estudiantes ────────────────────────────────────────────────────────────

#[debug_handler]
async fn create_student(
    State(ctx): State<AppContext>,
    _: RequirePermission<StudentManage>,
    Json(req): Json<CreateStudentRequest>,
) -> Result<Response> {
    req.validate().map_err(errors::validation_error)?;
    format::render()
        .status(StatusCode::CREATED)
        .json(students::create(&ctx, &req).await?)
}

#[debug_handler]
async fn list_students(
    State(ctx): State<AppContext>,
    Query(pagination): Query<PaginationQuery>,
    _: RequirePermission<StudentRead>,
) -> Result<Response> {
    format::json(students::list(&ctx, &pagination).await?)
}

#[debug_handler]
async fn get_student(
    State(ctx): State<AppContext>,
    Path(id): Path<Uuid>,
    _: RequirePermission<StudentRead>,
) -> Result<Response> {
    format::json(students::get(&ctx, id).await?)
}

#[debug_handler]
async fn update_student(
    State(ctx): State<AppContext>,
    Path(id): Path<Uuid>,
    _: RequirePermission<StudentManage>,
    Json(req): Json<UpdateStudentRequest>,
) -> Result<Response> {
    req.validate().map_err(errors::validation_error)?;
    format::json(students::update(&ctx, id, &req).await?)
}

#[debug_handler]
async fn delete_student(
    State(ctx): State<AppContext>,
    Path(id): Path<Uuid>,
    _: RequirePermission<StudentManage>,
) -> Result<Response> {
    students::delete(&ctx, id).await?;
    format::render().status(StatusCode::NO_CONTENT).empty()
}

// ── Representantes ─────────────────────────────────────────────────────────

#[debug_handler]
async fn create_guardian(
    State(ctx): State<AppContext>,
    _: RequirePermission<GuardianManage>,
    Json(req): Json<CreateGuardianRequest>,
) -> Result<Response> {
    req.validate().map_err(errors::validation_error)?;
    format::render()
        .status(StatusCode::CREATED)
        .json(guardians::create(&ctx, &req).await?)
}

#[debug_handler]
async fn list_guardians(
    State(ctx): State<AppContext>,
    Query(pagination): Query<PaginationQuery>,
    _: RequirePermission<GuardianRead>,
) -> Result<Response> {
    format::json(guardians::list(&ctx, &pagination).await?)
}

#[debug_handler]
async fn get_guardian(
    State(ctx): State<AppContext>,
    Path(id): Path<Uuid>,
    _: RequirePermission<GuardianRead>,
) -> Result<Response> {
    format::json(guardians::get(&ctx, id).await?)
}

#[debug_handler]
async fn update_guardian(
    State(ctx): State<AppContext>,
    Path(id): Path<Uuid>,
    _: RequirePermission<GuardianManage>,
    Json(req): Json<UpdateGuardianRequest>,
) -> Result<Response> {
    req.validate().map_err(errors::validation_error)?;
    format::json(guardians::update(&ctx, id, &req).await?)
}

#[debug_handler]
async fn delete_guardian(
    State(ctx): State<AppContext>,
    Path(id): Path<Uuid>,
    _: RequirePermission<GuardianManage>,
) -> Result<Response> {
    guardians::delete(&ctx, id).await?;
    format::render().status(StatusCode::NO_CONTENT).empty()
}

// ── Vínculos estudiante-representante ──────────────────────────────────────

#[debug_handler]
async fn link_guardian(
    State(ctx): State<AppContext>,
    Path(student_id): Path<Uuid>,
    _: RequirePermission<GuardianManage>,
    Json(req): Json<LinkGuardianRequest>,
) -> Result<Response> {
    req.validate().map_err(errors::validation_error)?;
    format::render()
        .status(StatusCode::CREATED)
        .json(links::link(&ctx, student_id, &req).await?)
}

#[debug_handler]
async fn list_student_guardians(
    State(ctx): State<AppContext>,
    Path(student_id): Path<Uuid>,
    Query(pagination): Query<PaginationQuery>,
    _: RequirePermission<GuardianRead>,
) -> Result<Response> {
    format::json(links::list_for_student(&ctx, student_id, &pagination).await?)
}

#[debug_handler]
async fn unlink_guardian(
    State(ctx): State<AppContext>,
    Path((student_id, guardian_id)): Path<(Uuid, Uuid)>,
    _: RequirePermission<GuardianManage>,
) -> Result<Response> {
    links::unlink(&ctx, student_id, guardian_id).await?;
    format::render().status(StatusCode::NO_CONTENT).empty()
}

pub fn routes() -> Routes {
    Routes::new()
        .prefix("/api/v1")
        .add("/people", get(list_people).post(create_person))
        .add(
            "/people/{id}",
            get(get_person).patch(update_person).delete(delete_person),
        )
        .add("/people/{id}/profiles", get(get_person_profiles))
        .add("/employees", get(list_employees).post(create_employee))
        .add(
            "/employees/{id}",
            get(get_employee)
                .patch(update_employee)
                .delete(delete_employee),
        )
        .add("/students", get(list_students).post(create_student))
        .add(
            "/students/{id}",
            get(get_student)
                .patch(update_student)
                .delete(delete_student),
        )
        .add("/guardians", get(list_guardians).post(create_guardian))
        .add(
            "/guardians/{id}",
            get(get_guardian)
                .patch(update_guardian)
                .delete(delete_guardian),
        )
        .add(
            "/students/{student_id}/guardians",
            get(list_student_guardians).post(link_guardian),
        )
        .add(
            "/students/{student_id}/guardians/{guardian_id}",
            axum::routing::delete(unlink_guardian),
        )
}
