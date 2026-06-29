use axum::{
    Json,
    extract::{Path, State},
    http::StatusCode,
};
use uuid::Uuid;

use crate::core::authz::{EvaluationManage, EvaluationRead, RequirePermission};
use crate::core::errors::AppError;
use crate::core::state::AppState;
use crate::modules::grading::dto::{CreateEvaluationRequest, EvaluationResponse};
use crate::modules::grading::services;

// ── Evaluations ────────────────────────────────────────────────────────

pub async fn create_evaluation(
    State(state): State<AppState>,
    _: RequirePermission<EvaluationManage>,
    Json(req): Json<CreateEvaluationRequest>,
) -> Result<(StatusCode, Json<EvaluationResponse>), AppError> {
    let response = services::create_evaluation(&state, req).await?;
    Ok((StatusCode::CREATED, Json(response)))
}

pub async fn list_evaluations(
    State(state): State<AppState>,
    _: RequirePermission<EvaluationRead>,
    axum::extract::Query(query): axum::extract::Query<
        crate::modules::grading::dto::ListEvaluationsQuery,
    >,
) -> Result<Json<crate::core::pagination::Page<EvaluationResponse>>, AppError> {
    let response = services::list_evaluations(&state, query).await?;
    Ok(Json(response))
}

pub async fn get_evaluation(
    State(state): State<AppState>,
    _: RequirePermission<EvaluationRead>,
    Path(id): Path<Uuid>,
) -> Result<Json<EvaluationResponse>, AppError> {
    let response = services::get_evaluation(&state, id).await?;
    Ok(Json(response))
}

pub async fn delete_evaluation(
    State(state): State<AppState>,
    _: RequirePermission<EvaluationManage>,
    Path(id): Path<Uuid>,
) -> Result<StatusCode, AppError> {
    services::delete_evaluation(&state, id).await?;
    Ok(StatusCode::NO_CONTENT)
}
