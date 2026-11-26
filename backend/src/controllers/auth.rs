//! Controladores de identidad: HTTP fino.
//!
//! Cada handler extrae la request, valida la forma, invoca al servicio de
//! dominio y mapea la respuesta. La lógica de negocio vive en
//! `services/identity/`.

use std::net::SocketAddr;

use axum::{
    extract::ConnectInfo,
    http::{HeaderMap, StatusCode},
};
use loco_rs::prelude::*;

use crate::{
    app_settings,
    auth::CurrentUser,
    controllers::logo::render_logo,
    core::login_limit,
    errors,
    services::{identity::auth as auth_service, school_profile::cache},
    views::auth::{
        BootstrapParams, BootstrapResponse, ChangePasswordRequest, ForgotParams, LoginParams,
        ResetParams,
    },
};

/// Crea el primer usuario del sistema (Director de facto).
///
/// Idempotente: si ya existe al menos un usuario responde `409 bootstrap_done`.
/// No devuelve token: el cliente inicia sesión después.
#[debug_handler]
async fn bootstrap(
    State(ctx): State<AppContext>,
    Json(params): Json<BootstrapParams>,
) -> Result<Response> {
    params.validate().map_err(errors::validation_error)?;

    let (user, role) = auth_service::bootstrap(&ctx, &params).await?;

    format::render()
        .status(StatusCode::CREATED)
        .json(BootstrapResponse::new(&user, role))
}

/// Inicia sesión y devuelve un JWT con claims tipados (`sub`, `username`,
/// `email`, `role`, `employee_id`).
///
/// `identifier` acepta el email o el alias de acceso (`username`).
#[debug_handler]
async fn login(
    State(ctx): State<AppContext>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    Json(params): Json<LoginParams>,
) -> Result<Response> {
    let limits = app_settings::login_limit(&ctx);
    let limiter = login_limit::handle(&ctx);
    if limiter.is_blocked(peer.ip(), &params.identifier, limits) {
        return Err(errors::too_many_requests());
    }

    match auth_service::login(&ctx, &params).await {
        Ok(response) => {
            limiter.clear_account(peer.ip(), &params.identifier);
            format::json(response)
        }
        Err(error) => {
            if is_failed_credential(&error) {
                limiter.register_failure(peer.ip(), &params.identifier, limits);
            }
            Err(error)
        }
    }
}

/// Solo se contabilizan los fallos de credenciales: un error de BD o de firma
/// del JWT no debe consumir el presupuesto de intentos del usuario.
fn is_failed_credential(error: &Error) -> bool {
    match error {
        Error::Unauthorized(_) => true,
        Error::CustomError(status, detail) => {
            (*status == StatusCode::UNAUTHORIZED || *status == StatusCode::FORBIDDEN)
                && matches!(
                    detail.error.as_deref(),
                    Some("invalid_credentials" | "inactive_user")
                )
        }
        _ => false,
    }
}

/// Genera un token de recuperación y envía el email (mailer stub en dev/test).
/// Nunca revela si el email existe.
#[debug_handler]
async fn forgot(
    State(ctx): State<AppContext>,
    Json(params): Json<ForgotParams>,
) -> Result<Response> {
    auth_service::forgot(&ctx, &params).await?;
    format::json(())
}

/// Restablece la contraseña con el token de recuperación.
#[debug_handler]
async fn reset(State(ctx): State<AppContext>, Json(params): Json<ResetParams>) -> Result<Response> {
    params.validate().map_err(errors::validation_error)?;
    auth_service::reset(&ctx, &params).await?;
    format::json(())
}

/// Devuelve el usuario autenticado a partir de los claims tipados.
#[debug_handler]
async fn current(user: CurrentUser, State(ctx): State<AppContext>) -> Result<Response> {
    format::json(auth_service::current(&ctx, user.0.sub, &user.0.role).await?)
}

/// Cambia la contraseña del usuario autenticado. No invalidar el JWT en curso:
/// el interceptor de sesión solo cierra sesión con `401`.
#[debug_handler]
async fn change_password(
    State(ctx): State<AppContext>,
    user: CurrentUser,
    Json(req): Json<ChangePasswordRequest>,
) -> Result<Response> {
    req.validate().map_err(errors::validation_error)?;
    auth_service::change_password(&ctx, user.0.sub, &req).await?;
    format::json(())
}

/// Estado público para el asistente de configuración del frontend.
///
/// No exige JWT: solo expone booleanos y metadatos del encabezado del plantel.
#[debug_handler]
async fn public_context(State(ctx): State<AppContext>) -> Result<Response> {
    format::json(auth_service::public_context(&ctx).await?)
}

/// Logo del plantel servido públicamente para el encabezado del asistente.
#[debug_handler]
async fn public_logo(State(ctx): State<AppContext>, headers: HeaderMap) -> Result<Response> {
    let profile = cache::cached(&ctx).await?;
    render_logo(
        profile.as_ref(),
        &headers,
        "public, max-age=86400, must-revalidate",
    )
}

pub fn routes() -> Routes {
    Routes::new()
        .prefix("/api/v1/auth")
        .add("/bootstrap", post(bootstrap))
        .add("/login", post(login))
        .add("/forgot", post(forgot))
        .add("/reset", post(reset))
        .add("/change-password", post(change_password))
        .add("/current", get(current))
        .add("/public-context", get(public_context))
        .add("/public-logo", get(public_logo))
}
