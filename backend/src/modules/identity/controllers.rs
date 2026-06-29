use axum::{
    Json,
    extract::{Path, State},
    http::{HeaderMap, StatusCode},
};
use uuid::Uuid;

use crate::core::authz::{RequirePermission, UserManage, UserRead};
use crate::core::errors::AppError;
use crate::core::extraction::AuthUser;
use crate::core::state::AppState;
use crate::modules::identity::dto::{
    AdminResetPasswordRequest, BootstrapRequest, BootstrapResponse, CreateUserRequest,
    LoginRequest, LoginResponse, UpdateUserRequest, UserResponse,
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

// ── Gestión de usuarios (backfill mini) ───────────────────────────────
pub async fn create_user(
    State(state): State<AppState>,
    auth: AuthUser,
    _: RequirePermission<UserManage>,
    Json(req): Json<CreateUserRequest>,
) -> Result<(StatusCode, Json<UserResponse>), AppError> {
    let response = services::create_user(&state, auth.user_id, None, req).await?;
    Ok((StatusCode::CREATED, Json(response)))
}

pub async fn list_users(
    State(state): State<AppState>,
    _: RequirePermission<UserRead>,
    axum::extract::Query(query): axum::extract::Query<
        crate::modules::identity::dto::ListUsersQuery,
    >,
) -> Result<Json<crate::core::pagination::Page<UserResponse>>, AppError> {
    let response = services::list_users(&state, query).await?;
    Ok(Json(response))
}

pub async fn get_user(
    State(state): State<AppState>,
    _: RequirePermission<UserRead>,
    Path(id): Path<Uuid>,
) -> Result<Json<UserResponse>, AppError> {
    let response = services::get_user(&state, id).await?;
    Ok(Json(response))
}

pub async fn update_user(
    State(state): State<AppState>,
    auth: AuthUser,
    _: RequirePermission<UserManage>,
    Path(id): Path<Uuid>,
    Json(req): Json<UpdateUserRequest>,
) -> Result<Json<UserResponse>, AppError> {
    let response = services::update_user(&state, auth.user_id, None, id, req).await?;
    Ok(Json(response))
}

pub async fn delete_user(
    State(state): State<AppState>,
    auth: AuthUser,
    _: RequirePermission<UserManage>,
    Path(id): Path<Uuid>,
) -> Result<StatusCode, AppError> {
    services::delete_user(&state, auth.user_id, None, &auth.role, id).await?;
    Ok(StatusCode::NO_CONTENT)
}

pub async fn admin_reset_password(
    State(state): State<AppState>,
    auth: AuthUser,
    _: RequirePermission<UserManage>,
    Path(id): Path<Uuid>,
    Json(req): Json<AdminResetPasswordRequest>,
) -> Result<StatusCode, AppError> {
    services::admin_reset_password(&state, auth.user_id, None, id, req).await?;
    Ok(StatusCode::NO_CONTENT)
}
