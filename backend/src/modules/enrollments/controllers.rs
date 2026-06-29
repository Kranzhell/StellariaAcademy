use axum::{
    Json,
    extract::{Path, Query, State},
    http::StatusCode,
};
use uuid::Uuid;

use crate::core::authz::{RequirePermission, SubjectManage, SubjectRead};
use crate::core::errors::AppError;
use crate::core::pagination::Page;
use crate::core::state::AppState;
use crate::modules::enrollments::dto::{CreateSubjectRequest, ListSubjectsQuery, SubjectResponse};
use crate::modules::enrollments::services;

// ── Subjects ───────────────────────────────────────────────────────────

pub async fn create_subject(
    State(state): State<AppState>,
    _: RequirePermission<SubjectManage>,
    Json(req): Json<CreateSubjectRequest>,
) -> Result<(StatusCode, Json<SubjectResponse>), AppError> {
    let response = services::create_subject(&state, req).await?;
    Ok((StatusCode::CREATED, Json(response)))
}

pub async fn list_subjects(
    State(state): State<AppState>,
    _: RequirePermission<SubjectRead>,
    Query(query): Query<ListSubjectsQuery>,
) -> Result<Json<Page<SubjectResponse>>, AppError> {
    let response = services::list_subjects(&state, query).await?;
    Ok(Json(response))
}

pub async fn get_subject(
    State(state): State<AppState>,
    _: RequirePermission<SubjectRead>,
    Path(id): Path<Uuid>,
) -> Result<Json<SubjectResponse>, AppError> {
    let response = services::get_subject(&state, id).await?;
    Ok(Json(response))
}

pub async fn delete_subject(
    State(state): State<AppState>,
    _: RequirePermission<SubjectManage>,
    Path(id): Path<Uuid>,
) -> Result<StatusCode, AppError> {
    services::delete_subject(&state, id).await?;
    Ok(StatusCode::NO_CONTENT)
}
