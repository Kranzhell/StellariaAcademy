use axum::{
    Json,
    extract::{Path, Query, State},
    http::StatusCode,
};
use serde::Deserialize;
use uuid::Uuid;

use crate::core::authz::{
    EvaluationManage, EvaluationRead, GradeManage, GradeRead, RequirePermission,
};
use crate::core::errors::AppError;
use crate::core::scope::TeacherScope;
use crate::core::state::AppState;
use crate::modules::grading::dto::{
    CreateEvaluationRequest, CreateGradeRequest, CreateTermResultRequest, EvaluationResponse,
    GradeResponse, GradebookQuery, GradebookResponse, ListGradesQuery, ListTermResultsQuery,
    MyScopeResponse, SupersedeGradeRequest, TermResultResponse,
};
use crate::modules::grading::services;

// ── Evaluations ────────────────────────────────────────────────────────

pub async fn create_evaluation(
    State(state): State<AppState>,
    _: RequirePermission<EvaluationManage>,
    scope: TeacherScope,
    Json(req): Json<CreateEvaluationRequest>,
) -> Result<(StatusCode, Json<EvaluationResponse>), AppError> {
    let response = services::create_evaluation(&state, req, Some(&scope)).await?;
    Ok((StatusCode::CREATED, Json(response)))
}

pub async fn list_evaluations(
    State(state): State<AppState>,
    _: RequirePermission<EvaluationRead>,
    scope: TeacherScope,
    Query(query): Query<crate::modules::grading::dto::ListEvaluationsQuery>,
) -> Result<Json<crate::core::pagination::Page<EvaluationResponse>>, AppError> {
    let response = services::list_evaluations(&state, query, Some(&scope)).await?;
    Ok(Json(response))
}

pub async fn get_evaluation(
    State(state): State<AppState>,
    _: RequirePermission<EvaluationRead>,
    scope: TeacherScope,
    Path(id): Path<Uuid>,
) -> Result<Json<EvaluationResponse>, AppError> {
    let response = services::get_evaluation(&state, id, Some(&scope)).await?;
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

// ── Student evaluation grades ──────────────────────────────────────────

pub async fn create_grade(
    State(state): State<AppState>,
    _: RequirePermission<GradeManage>,
    scope: TeacherScope,
    Json(req): Json<CreateGradeRequest>,
) -> Result<(StatusCode, Json<GradeResponse>), AppError> {
    let response = services::create_grade(&state, req, Some(&scope)).await?;
    Ok((StatusCode::CREATED, Json(response)))
}

pub async fn list_grades(
    State(state): State<AppState>,
    _: RequirePermission<GradeRead>,
    scope: TeacherScope,
    Query(query): Query<ListGradesQuery>,
) -> Result<Json<crate::core::pagination::Page<GradeResponse>>, AppError> {
    let response = services::list_grades(&state, query, Some(&scope)).await?;
    Ok(Json(response))
}

pub async fn get_grade(
    State(state): State<AppState>,
    _: RequirePermission<GradeRead>,
    scope: TeacherScope,
    Path(id): Path<Uuid>,
) -> Result<Json<GradeResponse>, AppError> {
    let response = services::get_grade(&state, id, Some(&scope)).await?;
    Ok(Json(response))
}

pub async fn supersede_grade(
    State(state): State<AppState>,
    _: RequirePermission<GradeManage>,
    scope: TeacherScope,
    Path(id): Path<Uuid>,
    Json(req): Json<SupersedeGradeRequest>,
) -> Result<Json<GradeResponse>, AppError> {
    let response = services::supersede_grade(&state, id, req, Some(&scope)).await?;
    Ok(Json(response))
}

#[derive(Debug, Deserialize)]
pub struct VoidGradeBody {
    pub reason: String,
}

pub async fn void_grade(
    State(state): State<AppState>,
    _: RequirePermission<GradeManage>,
    scope: TeacherScope,
    Path(id): Path<Uuid>,
    Json(body): Json<VoidGradeBody>,
) -> Result<StatusCode, AppError> {
    services::void_grade_endpoint(&state, id, &body.reason, Some(&scope)).await?;
    Ok(StatusCode::NO_CONTENT)
}

// ── Term subject results ──────────────────────────────────────────────

pub async fn create_term_result(
    State(state): State<AppState>,
    _: RequirePermission<GradeManage>,
    scope: TeacherScope,
    Json(req): Json<CreateTermResultRequest>,
) -> Result<(StatusCode, Json<TermResultResponse>), AppError> {
    let response = services::create_term_result(&state, req, Some(&scope)).await?;
    Ok((StatusCode::CREATED, Json(response)))
}

pub async fn list_term_results(
    State(state): State<AppState>,
    _: RequirePermission<GradeRead>,
    scope: TeacherScope,
    Query(query): Query<ListTermResultsQuery>,
) -> Result<Json<crate::core::pagination::Page<TermResultResponse>>, AppError> {
    let response = services::list_term_results(&state, query, Some(&scope)).await?;
    Ok(Json(response))
}

pub async fn get_term_result(
    State(state): State<AppState>,
    _: RequirePermission<GradeRead>,
    scope: TeacherScope,
    Path(id): Path<Uuid>,
) -> Result<Json<TermResultResponse>, AppError> {
    let response = services::get_term_result(&state, id, Some(&scope)).await?;
    Ok(Json(response))
}

// ── Gradebook + my-scope (Iter 22) ────────────────────────────────────

pub async fn get_gradebook(
    State(state): State<AppState>,
    _: RequirePermission<GradeRead>,
    scope: TeacherScope,
    Query(query): Query<GradebookQuery>,
) -> Result<Json<GradebookResponse>, AppError> {
    let response =
        services::get_gradebook(&state, query.course_subject_id, query.term_id, Some(&scope))
            .await?;
    Ok(Json(response))
}

pub async fn my_scope(
    State(state): State<AppState>,
    _: RequirePermission<GradeRead>,
    scope: TeacherScope,
) -> Result<Json<MyScopeResponse>, AppError> {
    let response = services::my_scope(&state, &scope).await?;
    Ok(Json(response))
}
