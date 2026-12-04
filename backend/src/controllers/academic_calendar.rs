
use axum::extract::{Path, Query};
use axum::http::StatusCode;
use loco_rs::prelude::*;
use uuid::Uuid;

use crate::{
    auth::CurrentUser,
    core::authz::{
        AcademicCalendarManage, AcademicCalendarRead, AnnualResultManage, EnrollmentManage,
        Permission, RequirePermission, Role,
    },
    errors,
    services::{
        academic_calendar::{levels, terms, years},
        audit::AuditActor,
        enrollments::{clone as structure_clone, year_promotion as year_promotion_service},
    },
    views::academic_calendar::{
        CloneStructurePreviewQuery, CloneStructureRequest, CreateSchoolYearRequest,
        ListSchoolYearsQuery, PromoteYearPreviewQuery, PromoteYearRequest, UpdateLevelRequest,
        UpdateSchoolYearRequest, UpdateTermRequest,
    },
};


#[debug_handler]
async fn list_school_years(
    State(ctx): State<AppContext>,
    Query(query): Query<ListSchoolYearsQuery>,
    _: RequirePermission<AcademicCalendarRead>,
) -> Result<Response> {
    format::json(years::list(&ctx, &query).await?)
}

#[debug_handler]
async fn create_school_year(
    State(ctx): State<AppContext>,
    _: RequirePermission<AcademicCalendarManage>,
    Json(params): Json<CreateSchoolYearRequest>,
) -> Result<Response> {
    params.validate().map_err(errors::validation_error)?;
    let created = years::create(&ctx, &params).await?;
    format::render().status(StatusCode::CREATED).json(created)
}

#[debug_handler]
async fn get_school_year(
    State(ctx): State<AppContext>,
    Path(id): Path<Uuid>,
    _: RequirePermission<AcademicCalendarRead>,
) -> Result<Response> {
    format::json(years::get(&ctx, id).await?)
}

#[debug_handler]
async fn update_school_year(
    State(ctx): State<AppContext>,
    Path(id): Path<Uuid>,
    user: CurrentUser,
    _: RequirePermission<AcademicCalendarManage>,
    Json(params): Json<UpdateSchoolYearRequest>,
) -> Result<Response> {
    params.validate().map_err(errors::validation_error)?;
    let actor = AuditActor::new(Some(user.0.sub), user.0.employee_id);
    format::json(years::update(&ctx, id, &params, &actor).await?)
}

#[debug_handler]
async fn close_year_impact(
    State(ctx): State<AppContext>,
    Path(id): Path<Uuid>,
    _: RequirePermission<AcademicCalendarManage>,
) -> Result<Response> {
    format::json(years::close_impact(&ctx, id).await?)
}

#[debug_handler]
async fn consolidate_annual_results(
    State(ctx): State<AppContext>,
    Path(id): Path<Uuid>,
    user: CurrentUser,
    _: RequirePermission<AnnualResultManage>,
) -> Result<Response> {
    let actor = AuditActor::new(Some(user.0.sub), user.0.employee_id);
    format::json(years::consolidate_annual_results(&ctx, id, &actor).await?)
}

#[debug_handler]
async fn clone_structure_preview(
    State(ctx): State<AppContext>,
    Path(id): Path<Uuid>,
    Query(query): Query<CloneStructurePreviewQuery>,
    _: RequirePermission<AcademicCalendarManage>,
) -> Result<Response> {
    query.validate(id).map_err(errors::validation_error)?;
    format::json(structure_clone::preview(&ctx, id, &query).await?)
}

#[debug_handler]
async fn clone_structure(
    State(ctx): State<AppContext>,
    Path(id): Path<Uuid>,
    user: CurrentUser,
    _: RequirePermission<AcademicCalendarManage>,
    Json(params): Json<CloneStructureRequest>,
) -> Result<Response> {
    params.validate(id).map_err(errors::validation_error)?;
    let actor = AuditActor::new(Some(user.0.sub), user.0.employee_id);
    format::render()
        .status(StatusCode::CREATED)
        .json(structure_clone::clone_structure(&ctx, id, &params, &actor).await?)
}

#[debug_handler]
async fn promote_year_preview(
    State(ctx): State<AppContext>,
    Path(id): Path<Uuid>,
    Query(query): Query<PromoteYearPreviewQuery>,
    _: RequirePermission<EnrollmentManage>,
) -> Result<Response> {
    query.validate(id).map_err(errors::validation_error)?;
    format::json(year_promotion_service::preview(&ctx, id, &query).await?)
}

#[debug_handler]
async fn promote_year(
    State(ctx): State<AppContext>,
    Path(id): Path<Uuid>,
    user: CurrentUser,
    _: RequirePermission<EnrollmentManage>,
    Json(req): Json<PromoteYearRequest>,
) -> Result<Response> {
    req.validate(id).map_err(errors::validation_error)?;
    if req.auto_expand_capacity {
        let can_expand = Role::from_claim(&user.0.role)
            .is_some_and(|role| role.has_permission(Permission::CourseManage));
        if !can_expand {
            return Err(errors::forbidden());
        }
    }
    let actor = AuditActor::new(Some(user.0.sub), user.0.employee_id);
    format::json(year_promotion_service::promote_year(&ctx, id, &req, &actor).await?)
}


#[debug_handler]
async fn list_terms(
    State(ctx): State<AppContext>,
    Path(year_id): Path<Uuid>,
    _: RequirePermission<AcademicCalendarRead>,
) -> Result<Response> {
    format::json(terms::list(&ctx, year_id).await?)
}

#[debug_handler]
async fn get_term(
    State(ctx): State<AppContext>,
    Path((year_id, term_id)): Path<(Uuid, Uuid)>,
    _: RequirePermission<AcademicCalendarRead>,
) -> Result<Response> {
    format::json(terms::get(&ctx, year_id, term_id).await?)
}

#[debug_handler]
async fn update_term(
    State(ctx): State<AppContext>,
    Path((year_id, term_id)): Path<(Uuid, Uuid)>,
    user: CurrentUser,
    _: RequirePermission<AcademicCalendarManage>,
    Json(params): Json<UpdateTermRequest>,
) -> Result<Response> {
    params.validate().map_err(errors::validation_error)?;
    let actor = AuditActor::new(Some(user.0.sub), user.0.employee_id);
    format::json(terms::update(&ctx, year_id, term_id, &params, &actor).await?)
}

#[debug_handler]
async fn close_term_impact(
    State(ctx): State<AppContext>,
    Path((year_id, term_id)): Path<(Uuid, Uuid)>,
    _: RequirePermission<AcademicCalendarManage>,
) -> Result<Response> {
    format::json(terms::close_impact(&ctx, year_id, term_id).await?)
}


#[debug_handler]
async fn list_levels(
    State(ctx): State<AppContext>,
    _: RequirePermission<AcademicCalendarRead>,
) -> Result<Response> {
    format::json(levels::list(&ctx).await?)
}

#[debug_handler]
async fn get_level(
    State(ctx): State<AppContext>,
    Path(id): Path<Uuid>,
    _: RequirePermission<AcademicCalendarRead>,
) -> Result<Response> {
    format::json(levels::get(&ctx, id).await?)
}

#[debug_handler]
async fn update_level(
    State(ctx): State<AppContext>,
    Path(id): Path<Uuid>,
    _: RequirePermission<AcademicCalendarManage>,
    Json(params): Json<UpdateLevelRequest>,
) -> Result<Response> {
    format::json(levels::update_is_active(&ctx, id, params.is_active).await?)
}

pub fn routes() -> Routes {
    Routes::new()
        .prefix("/api/v1")
        .add(
            "/school-years",
            get(list_school_years).post(create_school_year),
        )
        .add(
            "/school-years/{id}",
            get(get_school_year).patch(update_school_year),
        )
        .add("/school-years/{id}/close-impact", get(close_year_impact))
        .add("/school-years/{id}/clone-structure", post(clone_structure))
        .add(
            "/school-years/{id}/clone-structure/preview",
            get(clone_structure_preview),
        )
        .add(
            "/school-years/{id}/promote-year/preview",
            get(promote_year_preview),
        )
        .add("/school-years/{id}/promote-year", post(promote_year))
        .add(
            "/school-years/{id}/annual-results/calculate",
            post(consolidate_annual_results),
        )
        .add("/school-years/{year_id}/terms", get(list_terms))
        .add(
            "/school-years/{year_id}/terms/{term_id}",
            get(get_term).patch(update_term),
        )
        .add(
            "/school-years/{year_id}/terms/{term_id}/close-impact",
            get(close_term_impact),
        )
        .add("/academic-levels", get(list_levels))
        .add("/academic-levels/{id}", get(get_level).patch(update_level))
}
