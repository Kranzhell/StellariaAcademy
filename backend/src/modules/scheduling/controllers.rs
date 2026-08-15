use axum::{
    Json,
    extract::{Path, Query, State},
    http::StatusCode,
};
use uuid::Uuid;

use crate::core::authz::{
    ClassroomManage, ClassroomRead, RequirePermission, ScheduleManage, ScheduleRead,
};
use crate::core::errors::AppError;
use crate::core::pagination::Page;
use crate::core::scope::TeacherScope;
use crate::core::state::AppState;
use crate::modules::scheduling::dto::{
    ClassroomResponse, CreateClassroomRequest, CreateScheduleSlotRequest, ListClassroomsQuery,
    ListScheduleSlotsQuery, PatchClassroomRequest, PatchScheduleSlotRequest, ScheduleSlotResponse,
};
use crate::modules::scheduling::services;

// ── Classrooms ──────────────────────────────────────────────────────────

pub async fn create_classroom(
    State(state): State<AppState>,
    _: RequirePermission<ClassroomManage>,
    Json(req): Json<CreateClassroomRequest>,
) -> Result<(StatusCode, Json<ClassroomResponse>), AppError> {
    let response = services::create_classroom(&state, req).await?;
    Ok((StatusCode::CREATED, Json(response)))
}

pub async fn list_classrooms(
    State(state): State<AppState>,
    _: RequirePermission<ClassroomRead>,
    Query(query): Query<ListClassroomsQuery>,
) -> Result<Json<Page<ClassroomResponse>>, AppError> {
    let response = services::list_classrooms(&state, query).await?;
    Ok(Json(response))
}

pub async fn get_classroom(
    State(state): State<AppState>,
    _: RequirePermission<ClassroomRead>,
    Path(id): Path<Uuid>,
) -> Result<Json<ClassroomResponse>, AppError> {
    let response = services::get_classroom(&state, id).await?;
    Ok(Json(response))
}

pub async fn delete_classroom(
    State(state): State<AppState>,
    _: RequirePermission<ClassroomManage>,
    Path(id): Path<Uuid>,
) -> Result<StatusCode, AppError> {
    services::delete_classroom(&state, id).await?;
    Ok(StatusCode::NO_CONTENT)
}

pub async fn patch_classroom(
    State(state): State<AppState>,
    _: RequirePermission<ClassroomManage>,
    Path(id): Path<Uuid>,
    Json(req): Json<PatchClassroomRequest>,
) -> Result<Json<ClassroomResponse>, AppError> {
    let response = services::patch_classroom(&state, id, req).await?;
    Ok(Json(response))
}

// ── Schedule slots ─────────────────────────────────────────────────────

pub async fn create_schedule_slot(
    State(state): State<AppState>,
    _: RequirePermission<ScheduleManage>,
    Json(req): Json<CreateScheduleSlotRequest>,
) -> Result<(StatusCode, Json<ScheduleSlotResponse>), AppError> {
    let response = services::create_schedule_slot(&state, req).await?;
    Ok((StatusCode::CREATED, Json(response)))
}

pub async fn list_schedule_slots(
    State(state): State<AppState>,
    _: RequirePermission<ScheduleRead>,
    scope: TeacherScope,
    Query(query): Query<ListScheduleSlotsQuery>,
) -> Result<Json<Page<ScheduleSlotResponse>>, AppError> {
    let response = services::list_schedule_slots(&state, query, Some(&scope)).await?;
    Ok(Json(response))
}

pub async fn get_schedule_slot(
    State(state): State<AppState>,
    _: RequirePermission<ScheduleRead>,
    scope: TeacherScope,
    Path(id): Path<Uuid>,
) -> Result<Json<ScheduleSlotResponse>, AppError> {
    let response = services::get_schedule_slot(&state, id, Some(&scope)).await?;
    Ok(Json(response))
}

pub async fn delete_schedule_slot(
    State(state): State<AppState>,
    _: RequirePermission<ScheduleManage>,
    Path(id): Path<Uuid>,
) -> Result<StatusCode, AppError> {
    services::delete_schedule_slot(&state, id).await?;
    Ok(StatusCode::NO_CONTENT)
}

pub async fn patch_schedule_slot(
    State(state): State<AppState>,
    _: RequirePermission<ScheduleManage>,
    Path(id): Path<Uuid>,
    Json(req): Json<PatchScheduleSlotRequest>,
) -> Result<Json<ScheduleSlotResponse>, AppError> {
    let response = services::patch_schedule_slot(&state, id, req).await?;
    Ok(Json(response))
}
