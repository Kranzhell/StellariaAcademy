use axum::{
    Json,
    extract::{Path, State},
    http::StatusCode,
};

use crate::core::authz::{AcademicCalendarManage, AcademicCalendarRead, RequirePermission};
use crate::core::errors::AppError;
use crate::core::state::AppState;
use crate::modules::academic_calendar::dto::{
    AcademicLevelResponse, AcademicTermResponse, CreateAcademicLevelRequest,
    CreateAcademicTermRequest, CreateSchoolYearRequest, SchoolYearResponse,
};
use crate::modules::academic_calendar::services;

pub async fn create_school_year(
    State(state): State<AppState>,
    _: RequirePermission<AcademicCalendarManage>,
    Json(req): Json<CreateSchoolYearRequest>,
) -> Result<(StatusCode, Json<SchoolYearResponse>), AppError> {
    let response = services::create_school_year(&state, req).await?;
    Ok((StatusCode::CREATED, Json(response)))
}

pub async fn list_school_years(
    State(state): State<AppState>,
    _: RequirePermission<AcademicCalendarRead>,
) -> Result<Json<Vec<SchoolYearResponse>>, AppError> {
    let response = services::list_school_years(&state).await?;
    Ok(Json(response))
}

pub async fn create_academic_term(
    State(state): State<AppState>,
    _: RequirePermission<AcademicCalendarManage>,
    Path(school_year_id): Path<uuid::Uuid>,
    Json(req): Json<CreateAcademicTermRequest>,
) -> Result<(StatusCode, Json<AcademicTermResponse>), AppError> {
    let response = services::create_academic_term(&state, school_year_id, req).await?;
    Ok((StatusCode::CREATED, Json(response)))
}

pub async fn list_academic_terms(
    State(state): State<AppState>,
    _: RequirePermission<AcademicCalendarRead>,
    Path(school_year_id): Path<uuid::Uuid>,
) -> Result<Json<Vec<AcademicTermResponse>>, AppError> {
    let response = services::list_academic_terms(&state, school_year_id).await?;
    Ok(Json(response))
}

pub async fn create_academic_level(
    State(state): State<AppState>,
    _: RequirePermission<AcademicCalendarManage>,
    Json(req): Json<CreateAcademicLevelRequest>,
) -> Result<(StatusCode, Json<AcademicLevelResponse>), AppError> {
    let response = services::create_academic_level(&state, req).await?;
    Ok((StatusCode::CREATED, Json(response)))
}

pub async fn list_academic_levels(
    State(state): State<AppState>,
    _: RequirePermission<AcademicCalendarRead>,
) -> Result<Json<Vec<AcademicLevelResponse>>, AppError> {
    let response = services::list_academic_levels(&state).await?;
    Ok(Json(response))
}
