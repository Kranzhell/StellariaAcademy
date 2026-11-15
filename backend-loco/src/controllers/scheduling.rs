//! Controladores de horarios: HTTP fino.
//!
//! Extracción, validación de forma, invocación al servicio de dominio y mapeo
//! de respuesta. Permisos: `*Read` para lectura y `*Manage` para escritura.

use axum::extract::{Path, Query};
use axum::http::StatusCode;
use loco_rs::prelude::*;
use uuid::Uuid;

use crate::{
    core::authz::{ClassroomManage, ClassroomRead, RequirePermission},
    errors,
    services::scheduling::classrooms,
    views::scheduling::{CreateClassroomRequest, ListClassroomsQuery, UpdateClassroomRequest},
};

// ── Classrooms ─────────────────────────────────────────────────────────────

#[debug_handler]
async fn create_classroom(
    State(ctx): State<AppContext>,
    _: RequirePermission<ClassroomManage>,
    Json(req): Json<CreateClassroomRequest>,
) -> Result<Response> {
    req.validate().map_err(errors::validation_error)?;
    format::render()
        .status(StatusCode::CREATED)
        .json(classrooms::create(&ctx, &req).await?)
}

#[debug_handler]
async fn list_classrooms(
    State(ctx): State<AppContext>,
    Query(query): Query<ListClassroomsQuery>,
    _: RequirePermission<ClassroomRead>,
) -> Result<Response> {
    format::json(classrooms::list(&ctx, &query).await?)
}

#[debug_handler]
async fn get_classroom(
    State(ctx): State<AppContext>,
    Path(id): Path<Uuid>,
    _: RequirePermission<ClassroomRead>,
) -> Result<Response> {
    format::json(classrooms::get(&ctx, id).await?)
}

#[debug_handler]
async fn update_classroom(
    State(ctx): State<AppContext>,
    Path(id): Path<Uuid>,
    _: RequirePermission<ClassroomManage>,
    Json(req): Json<UpdateClassroomRequest>,
) -> Result<Response> {
    req.validate().map_err(errors::validation_error)?;
    format::json(classrooms::update(&ctx, id, &req).await?)
}

#[debug_handler]
async fn delete_classroom(
    State(ctx): State<AppContext>,
    Path(id): Path<Uuid>,
    _: RequirePermission<ClassroomManage>,
) -> Result<Response> {
    classrooms::delete(&ctx, id).await?;
    format::render().status(StatusCode::NO_CONTENT).empty()
}

pub fn routes() -> Routes {
    Routes::new()
        .prefix("/api/v1")
        .add("/classrooms", get(list_classrooms).post(create_classroom))
        .add(
            "/classrooms/{id}",
            get(get_classroom)
                .patch(update_classroom)
                .delete(delete_classroom),
        )
}
