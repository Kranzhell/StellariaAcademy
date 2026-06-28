use axum::{
    Json,
    extract::State,
    http::{HeaderMap, StatusCode},
};

use crate::core::errors::AppError;
use crate::core::state::AppState;
use crate::modules::identity::dto::{
    BootstrapRequest, BootstrapResponse, LoginRequest, LoginResponse,
};
use crate::modules::identity::services;

pub async fn bootstrap(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<BootstrapRequest>,
) -> Result<(StatusCode, Json<BootstrapResponse>), AppError> {
    let token = headers
        .get("X-Bootstrap-Token")
        .and_then(|v| v.to_str().ok())
        .map(|s| s.to_string());
    let response = services::bootstrap_user(&state, req, token.as_deref()).await?;
    Ok((StatusCode::CREATED, Json(response)))
}

pub async fn login(
    State(state): State<AppState>,
    Json(req): Json<LoginRequest>,
) -> Result<Json<LoginResponse>, AppError> {
    let response = services::login_user(&state, req).await?;
    Ok(Json(response))
}
