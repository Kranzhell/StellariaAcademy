use axum::{
    Json,
    extract::{Path, Query, State},
    http::StatusCode,
};
use uuid::Uuid;

use crate::core::authz::{AcademicCalendarManage, AcademicCalendarRead, RequirePermission};
use crate::core::errors::AppError;
use crate::core::pagination::Page;
use crate::core::state::AppState;
use crate::modules::academic_calendar::dto::{
    AcademicLevelResponse, AcademicTermResponse, CreateAcademicLevelRequest,
    CreateAcademicTermRequest, CreateSchoolYearRequest, ListAcademicLevelsQuery,
    ListAcademicTermsQuery, ListSchoolYearsQuery, SchoolYearResponse, UpdateAcademicTermRequest,
    UpdateSchoolYearRequest,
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
    Query(query): Query<ListSchoolYearsQuery>,
) -> Result<Json<Page<SchoolYearResponse>>, AppError> {
    Ok(Json(services::list_school_years(&state, query).await?))
}

pub async fn get_school_year(
    State(state): State<AppState>,
    _: RequirePermission<AcademicCalendarRead>,
    Path(id): Path<Uuid>,
) -> Result<Json<SchoolYearResponse>, AppError> {
    Ok(Json(services::get_school_year(&state, id).await?))
}

pub async fn update_school_year(
    State(state): State<AppState>,
    _: RequirePermission<AcademicCalendarManage>,
    Path(id): Path<Uuid>,
    Json(req): Json<UpdateSchoolYearRequest>,
) -> Result<Json<SchoolYearResponse>, AppError> {
    Ok(Json(services::update_school_year(&state, id, req).await?))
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
    Path(school_year_id): Path<Uuid>,
    Query(query): Query<ListAcademicTermsQuery>,
) -> Result<Json<Page<AcademicTermResponse>>, AppError> {
    Ok(Json(
        services::list_academic_terms(&state, school_year_id, query).await?,
    ))
}

pub async fn get_academic_term(
    State(state): State<AppState>,
    _: RequirePermission<AcademicCalendarRead>,
    Path((school_year_id, term_id)): Path<(Uuid, Uuid)>,
) -> Result<Json<AcademicTermResponse>, AppError> {
    Ok(Json(
        services::get_academic_term(&state, school_year_id, term_id).await?,
    ))
}

pub async fn update_academic_term(
    State(state): State<AppState>,
    _: RequirePermission<AcademicCalendarManage>,
    Path((school_year_id, term_id)): Path<(Uuid, Uuid)>,
    Json(req): Json<UpdateAcademicTermRequest>,
) -> Result<Json<AcademicTermResponse>, AppError> {
    Ok(Json(
        services::update_academic_term(&state, school_year_id, term_id, req).await?,
    ))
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
    Query(query): Query<ListAcademicLevelsQuery>,
) -> Result<Json<Page<AcademicLevelResponse>>, AppError> {
    Ok(Json(services::list_academic_levels(&state, query).await?))
}

pub async fn get_academic_level(
    State(state): State<AppState>,
    _: RequirePermission<AcademicCalendarRead>,
    Path(id): Path<Uuid>,
) -> Result<Json<AcademicLevelResponse>, AppError> {
    Ok(Json(services::get_academic_level(&state, id).await?))
}
