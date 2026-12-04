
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

#[debug_handler]
async fn forgot(
    State(ctx): State<AppContext>,
    Json(params): Json<ForgotParams>,
) -> Result<Response> {
    auth_service::forgot(&ctx, &params).await?;
    format::json(())
}

#[debug_handler]
async fn reset(State(ctx): State<AppContext>, Json(params): Json<ResetParams>) -> Result<Response> {
    params.validate().map_err(errors::validation_error)?;
    auth_service::reset(&ctx, &params).await?;
    format::json(())
}

#[debug_handler]
async fn current(user: CurrentUser, State(ctx): State<AppContext>) -> Result<Response> {
    format::json(auth_service::current(&ctx, user.0.sub, &user.0.role).await?)
}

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

#[debug_handler]
async fn public_context(State(ctx): State<AppContext>) -> Result<Response> {
    format::json(auth_service::public_context(&ctx).await?)
}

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
