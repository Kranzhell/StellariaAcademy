//! Controladores de horarios: HTTP fino.
//!
//! Extracción, validación de forma, invocación al servicio de dominio y mapeo
//! de respuesta. Permisos: `*Read` para lectura y `*Manage` para escritura.

use axum::extract::{Path, Query};
use axum::http::StatusCode;
use loco_rs::prelude::*;
use uuid::Uuid;

use crate::{
    core::authz::{
        ClassroomManage, ClassroomRead, RequirePermission, ScheduleManage, ScheduleRead,
    },
    errors,
    services::scheduling::{classrooms, slots},
    views::scheduling::{
        CreateClassroomRequest, CreateScheduleSlotRequest, ListClassroomsQuery,
        ListScheduleSlotsQuery, UpdateClassroomRequest, UpdateScheduleSlotRequest,
    },
};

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
    _: RequirePermission<ScheduleRead>,
) -> Result<Response> {
    format::json(slots::list(&ctx, &query).await?)
}

#[debug_handler]
async fn get_schedule_slot(
    State(ctx): State<AppContext>,
    Path(id): Path<Uuid>,
    _: RequirePermission<ScheduleRead>,
) -> Result<Response> {
    format::json(slots::get(&ctx, id).await?)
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
