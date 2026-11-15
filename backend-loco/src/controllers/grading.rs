//! Controladores de calificaciones: HTTP fino.
//!
//! Extracción, validación de forma, resolución del alcance (`GradingAccess`),
//! invocación al servicio de dominio y mapeo de respuesta. Los permisos de
//! lectura/escritura de grading los aporta RBAC; el recorte por materia lo
//! aplica el servicio con `TeacherScope`.

use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use loco_rs::prelude::*;
use uuid::Uuid;

use crate::{
    auth::CurrentUser,
    core::authz::{EvaluationManage, EvaluationRead, RequirePermission, Role},
    errors,
    services::{
        grading::{access::GradingAccess, evaluations},
        teaching::teacher_scope::{self, TeacherScope},
    },
    views::grading::{CreateEvaluationRequest, ListEvaluationsQuery, UpdateEvaluationRequest},
};

/// Resuelve el alcance de grading del solicitante una sola vez por petición.
async fn access_for(ctx: &AppContext, user: &CurrentUser) -> Result<GradingAccess> {
    let employee_id = user.0.employee_id;
    match Role::from_claim(&user.0.role) {
        Some(Role::Director | Role::Coordinator) => Ok(GradingAccess::full(employee_id)),
        Some(Role::Administrative) => Ok(GradingAccess::read_only(employee_id)),
        Some(Role::Teacher) => {
            let scope = match employee_id {
                Some(employee_id) => teacher_scope::resolve(ctx, employee_id).await?,
                None => TeacherScope::empty(),
            };
            Ok(GradingAccess::teacher(employee_id, scope))
        }
        None => Err(errors::forbidden()),
    }
}

// ── Evaluaciones ───────────────────────────────────────────────────────────

#[debug_handler]
async fn create_evaluation(
    State(ctx): State<AppContext>,
    Path(course_subject_id): Path<Uuid>,
    user: CurrentUser,
    _: RequirePermission<EvaluationManage>,
    Json(req): Json<CreateEvaluationRequest>,
) -> Result<Response> {
    req.validate().map_err(errors::validation_error)?;
    let access = access_for(&ctx, &user).await?;
    format::render()
        .status(StatusCode::CREATED)
        .json(evaluations::create(&ctx, course_subject_id, &req, &access).await?)
}

#[debug_handler]
async fn list_evaluations(
    State(ctx): State<AppContext>,
    Path(course_subject_id): Path<Uuid>,
    Query(query): Query<ListEvaluationsQuery>,
    user: CurrentUser,
    _: RequirePermission<EvaluationRead>,
) -> Result<Response> {
    let access = access_for(&ctx, &user).await?;
    format::json(evaluations::list(&ctx, course_subject_id, &query, &access).await?)
}

#[debug_handler]
async fn get_evaluation(
    State(ctx): State<AppContext>,
    Path(id): Path<Uuid>,
    user: CurrentUser,
    _: RequirePermission<EvaluationRead>,
) -> Result<Response> {
    let access = access_for(&ctx, &user).await?;
    format::json(evaluations::get(&ctx, id, &access).await?)
}

#[debug_handler]
async fn update_evaluation(
    State(ctx): State<AppContext>,
    Path(id): Path<Uuid>,
    user: CurrentUser,
    _: RequirePermission<EvaluationManage>,
    Json(req): Json<UpdateEvaluationRequest>,
) -> Result<Response> {
    req.validate().map_err(errors::validation_error)?;
    let access = access_for(&ctx, &user).await?;
    format::json(evaluations::update(&ctx, id, &req, &access).await?)
}

#[debug_handler]
async fn delete_evaluation(
    State(ctx): State<AppContext>,
    Path(id): Path<Uuid>,
    user: CurrentUser,
    _: RequirePermission<EvaluationManage>,
) -> Result<Response> {
    let access = access_for(&ctx, &user).await?;
    evaluations::delete(&ctx, id, &access).await?;
    format::render().status(StatusCode::NO_CONTENT).empty()
}

pub fn routes() -> Routes {
    Routes::new()
        .prefix("/api/v1")
        .add(
            "/course-subjects/{course_subject_id}/evaluations",
            get(list_evaluations).post(create_evaluation),
        )
        .add(
            "/evaluations/{id}",
            get(get_evaluation)
                .patch(update_evaluation)
                .delete(delete_evaluation),
        )
}
