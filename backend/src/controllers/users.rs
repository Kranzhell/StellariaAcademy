//! Controladores de administración de cuentas de usuario: HTTP fino.
//!
//! Extracción, validación de forma, invocación al servicio de dominio y mapeo
//! de respuesta. Permisos: `UserRead` para lectura y `UserManage` para alta y
//! reseteo de contraseña.

use axum::extract::{Path, Query};
use axum::http::StatusCode;
use loco_rs::prelude::*;
use uuid::Uuid;

use crate::{
    auth::CurrentUser,
    core::authz::{RequirePermission, UserManage, UserRead},
    errors,
    services::identity::users as users_service,
    views::users::{CreateUserRequest, ListUsersQuery},
};

#[debug_handler]
async fn create_user(
    State(ctx): State<AppContext>,
    _: RequirePermission<UserManage>,
    Json(req): Json<CreateUserRequest>,
) -> Result<Response> {
    req.validate().map_err(errors::validation_error)?;
    format::render()
        .status(StatusCode::CREATED)
        .json(users_service::create(&ctx, &req).await?)
}

#[debug_handler]
async fn list_users(
    State(ctx): State<AppContext>,
    Query(query): Query<ListUsersQuery>,
    _: RequirePermission<UserRead>,
) -> Result<Response> {
    format::json(users_service::list(&ctx, &query).await?)
}

#[debug_handler]
async fn get_user(
    State(ctx): State<AppContext>,
    Path(id): Path<Uuid>,
    _: RequirePermission<UserRead>,
) -> Result<Response> {
    format::json(users_service::get(&ctx, id).await?)
}

#[debug_handler]
async fn reset_user_password(
    State(ctx): State<AppContext>,
    Path(id): Path<Uuid>,
    user: CurrentUser,
    _: RequirePermission<UserManage>,
) -> Result<Response> {
    // Evita que quien administra se deje sin acceso antes de copiar la clave
    // temporal: su propia contraseña se cambia desde «Mi cuenta».
    if user.0.sub == id {
        return Err(errors::business_rule(
            "cannot_reset_own_password",
            "Use the account settings to change your own password",
        ));
    }
    format::json(users_service::reset_password(&ctx, id).await?)
}

pub fn routes() -> Routes {
    Routes::new()
        .prefix("/api/v1")
        .add("/users", get(list_users).post(create_user))
        .add("/users/{id}", get(get_user))
        .add("/users/{id}/reset-password", post(reset_user_password))
}
