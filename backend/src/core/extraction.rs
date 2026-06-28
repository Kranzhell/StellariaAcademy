use axum::{extract::FromRequestParts, http::request::Parts};

use crate::core::errors::AppError;
use crate::core::jwt::decode_token;
use crate::core::state::AppState;

pub struct AuthUser {
    pub user_id: uuid::Uuid,
    pub email: String,
    pub role: String,
}

impl FromRequestParts<AppState> for AuthUser {
    type Rejection = AppError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        let auth_header = parts
            .headers
            .get(axum::http::header::AUTHORIZATION)
            .and_then(|value| value.to_str().ok())
            .ok_or(AppError::InvalidCredentials)?;

        let token = auth_header
            .strip_prefix("Bearer ")
            .ok_or(AppError::InvalidCredentials)?
            .trim();

        let claims = decode_token(token, &state.jwt)?;
        let user_id = claims.user_id()?;

        Ok(AuthUser {
            user_id,
            email: claims.email,
            role: claims.role,
        })
    }
}
