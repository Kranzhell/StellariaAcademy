//! Controladores del calendario académico: HTTP fino.
//!
//! Extracción, validación de forma, invocación al servicio de dominio y mapeo
//! de respuesta. Permisos: `AcademicCalendarRead` para lectura y
//! `AcademicCalendarManage` para escritura.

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

// ── School years ───────────────────────────────────────────────────────────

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

/// Vista previa del impacto de cerrar el año (ADR-0025). Mismo permiso que
/// `update_school_year` porque anticipa una operación irreversible.
#[debug_handler]
async fn close_year_impact(
    State(ctx): State<AppContext>,
    Path(id): Path<Uuid>,
    _: RequirePermission<AcademicCalendarManage>,
) -> Result<Response> {
    format::json(years::close_impact(&ctx, id).await?)
}

/// Consolidación anual de oficina: idempotente, sin mutar el estado del año.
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

/// Vista previa de la clonación de estructura (ADR-0026). Solo lectura, con
/// el mismo permiso que la escritura porque anticipa una operación estructural.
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

/// Clona cursos, pensum y, opcionalmente, equipo y especialistas del año
/// origen al año destino. Todo ocurre en una sola transacción.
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

/// Vista previa de la promoción de todo un año escolar (ADR-0027). Solo
/// lectura, con el mismo permiso que la escritura porque anticipa la operación.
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

/// Promueve a todas las matrículas promocionables del año cerrado al año
/// destino, en una sola transacción (ADR-0027).
#[debug_handler]
async fn promote_year(
    State(ctx): State<AppContext>,
    Path(id): Path<Uuid>,
    user: CurrentUser,
    _: RequirePermission<EnrollmentManage>,
    Json(req): Json<PromoteYearRequest>,
) -> Result<Response> {
    req.validate(id).map_err(errors::validation_error)?;
    // Ampliar cupo es una decisión de gestión de cursos: EnrollmentManage no
    // basta (p. ej. Administración no tiene CourseManage).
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

// ── Academic terms (nested under school year) ──────────────────────────────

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

/// Vista previa del impacto de cerrar el lapso (Bloque 5). Mismo permiso que
/// `update_term` porque anticipa una operación de gestión del calendario.
#[debug_handler]
async fn close_term_impact(
    State(ctx): State<AppContext>,
    Path((year_id, term_id)): Path<(Uuid, Uuid)>,
    _: RequirePermission<AcademicCalendarManage>,
) -> Result<Response> {
    format::json(terms::close_impact(&ctx, year_id, term_id).await?)
}

// ── Academic levels ────────────────────────────────────────────────────────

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
