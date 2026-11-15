//! Controladores de horarios: HTTP fino.
//!
//! Extracción, validación de forma, invocación al servicio de dominio y mapeo
//! de respuesta. Permisos: `*Read` para lectura y `*Manage` para escritura.
//! Los docentes solo leen; su alcance se resuelve con `TeacherScope`.

use axum::extract::{Path, Query};
use axum::http::StatusCode;
use loco_rs::prelude::*;
use uuid::Uuid;

use crate::{
    auth::CurrentUser,
    core::authz::{
        ClassroomManage, ClassroomRead, RequirePermission, Role, ScheduleManage, ScheduleRead,
    },
    errors,
    services::{
        scheduling::{classrooms, slots},
        teaching::teacher_scope::{self, TeacherScope},
    },
    views::scheduling::{
        CreateClassroomRequest, CreateScheduleSlotRequest, ListClassroomsQuery,
        ListScheduleSlotsQuery, UpdateClassroomRequest, UpdateScheduleSlotRequest,
    },
};

/// Resuelve el alcance solo para docentes; el resto de roles ve todo.
async fn scope_for(ctx: &AppContext, user: &CurrentUser) -> Result<Option<TeacherScope>> {
    if Role::from_claim(&user.0.role) != Some(Role::Teacher) {
        return Ok(None);
    }
    match user.0.employee_id {
        Some(employee_id) => Ok(Some(teacher_scope::resolve(ctx, employee_id).await?)),
        // Un docente sin empleado vinculado no tiene alcance: lista vacía.
        None => Ok(Some(TeacherScope::empty())),
    }
}

// ── Classrooms ─────────────────────────────────────────────────────────────

#[debug_handler]
async fn create_classroom(
    State(ctx): State<AppContext>,
    _: RequirePermission<ClassroomManage>,
    Json(req): Json<CreateClassroomRequest>,
) -> Result<Response> {
    req.validate().map_err(errors::validation_error)?;
    format::render()
        .status(StatusCode::CREATED)
        .json(classrooms::create(&ctx, &req).await?)
}

#[debug_handler]
async fn list_classrooms(
    State(ctx): State<AppContext>,
    Query(query): Query<ListClassroomsQuery>,
    _: RequirePermission<ClassroomRead>,
) -> Result<Response> {
    format::json(classrooms::list(&ctx, &query).await?)
}

#[debug_handler]
async fn get_classroom(
    State(ctx): State<AppContext>,
    Path(id): Path<Uuid>,
    _: RequirePermission<ClassroomRead>,
) -> Result<Response> {
    format::json(classrooms::get(&ctx, id).await?)
}

#[debug_handler]
async fn update_classroom(
    State(ctx): State<AppContext>,
    Path(id): Path<Uuid>,
    _: RequirePermission<ClassroomManage>,
    Json(req): Json<UpdateClassroomRequest>,
) -> Result<Response> {
    req.validate().map_err(errors::validation_error)?;
    format::json(classrooms::update(&ctx, id, &req).await?)
}

#[debug_handler]
async fn delete_classroom(
    State(ctx): State<AppContext>,
    Path(id): Path<Uuid>,
    _: RequirePermission<ClassroomManage>,
) -> Result<Response> {
    classrooms::delete(&ctx, id).await?;
    format::render().status(StatusCode::NO_CONTENT).empty()
}

// ── Schedule slots ─────────────────────────────────────────────────────────

#[debug_handler]
async fn create_schedule_slot(
    State(ctx): State<AppContext>,
    _: RequirePermission<ScheduleManage>,
    Json(req): Json<CreateScheduleSlotRequest>,
) -> Result<Response> {
    req.validate().map_err(errors::validation_error)?;
    format::render()
        .status(StatusCode::CREATED)
        .json(slots::create(&ctx, &req).await?)
}

#[debug_handler]
async fn list_schedule_slots(
    State(ctx): State<AppContext>,
    Query(query): Query<ListScheduleSlotsQuery>,
    user: CurrentUser,
    _: RequirePermission<ScheduleRead>,
) -> Result<Response> {
    let scope = scope_for(&ctx, &user).await?;
    format::json(slots::list(&ctx, &query, scope.as_ref()).await?)
}

#[debug_handler]
async fn get_schedule_slot(
    State(ctx): State<AppContext>,
    Path(id): Path<Uuid>,
    user: CurrentUser,
    _: RequirePermission<ScheduleRead>,
) -> Result<Response> {
    let scope = scope_for(&ctx, &user).await?;
    format::json(slots::get(&ctx, id, scope.as_ref()).await?)
}

#[debug_handler]
async fn update_schedule_slot(
    State(ctx): State<AppContext>,
    Path(id): Path<Uuid>,
    _: RequirePermission<ScheduleManage>,
    Json(req): Json<UpdateScheduleSlotRequest>,
) -> Result<Response> {
    req.validate().map_err(errors::validation_error)?;
    format::json(slots::update(&ctx, id, &req).await?)
}

#[debug_handler]
async fn delete_schedule_slot(
    State(ctx): State<AppContext>,
    Path(id): Path<Uuid>,
    _: RequirePermission<ScheduleManage>,
) -> Result<Response> {
    slots::delete(&ctx, id).await?;
    format::render().status(StatusCode::NO_CONTENT).empty()
}

pub fn routes() -> Routes {
    Routes::new()
        .prefix("/api/v1")
        .add("/classrooms", get(list_classrooms).post(create_classroom))
        .add(
            "/classrooms/{id}",
            get(get_classroom)
                .patch(update_classroom)
                .delete(delete_classroom),
        )
        .add(
            "/schedule-slots",
            get(list_schedule_slots).post(create_schedule_slot),
        )
        .add(
            "/schedule-slots/{id}",
            get(get_schedule_slot)
                .patch(update_schedule_slot)
                .delete(delete_schedule_slot),
        )
}
