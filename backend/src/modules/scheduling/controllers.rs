use axum::{
    Json,
    extract::{Path, Query, State},
    http::StatusCode,
};
use uuid::Uuid;

use crate::core::authz::{ClassroomManage, ClassroomRead, RequirePermission};
use crate::core::errors::AppError;
use crate::core::pagination::Page;
use crate::core::state::AppState;
use crate::modules::scheduling::dto::{
    ClassroomResponse, CreateClassroomRequest, ListClassroomsQuery,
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
