use axum::{extract::FromRequestParts, http::request::Parts};

use crate::core::errors::AppError;

pub struct AuthUser {
    pub user_id: uuid::Uuid,
    pub email: String,
}

impl<S> FromRequestParts<S> for AuthUser
where
    S: Send + Sync,
{
    type Rejection = AppError;

    async fn from_request_parts(parts: &mut Parts, _state: &S) -> Result<Self, Self::Rejection> {
        let auth_header = parts
            .headers
            .get(axum::http::header::AUTHORIZATION)
            .and_then(|value| value.to_str().ok())
            .ok_or(AppError::InvalidCredentials)?;

        let token = auth_header
            .strip_prefix("Bearer ")
            .ok_or(AppError::InvalidCredentials)?;

        let secret = std::env::var("JWT_SECRET")
            .map_err(|_| AppError::Config("JWT_SECRET not set".into()))?;

        let token_data = jsonwebtoken::decode::<Claims>(
            token,
            &jsonwebtoken::DecodingKey::from_secret(secret.as_bytes()),
            &jsonwebtoken::Validation::default(),
        )
        .map_err(|_| AppError::InvalidCredentials)?;

        let user_id = uuid::Uuid::parse_str(&token_data.claims.sub)
            .map_err(|_| AppError::InvalidCredentials)?;

        Ok(AuthUser {
            user_id,
            email: token_data.claims.email,
        })
    }
}

#[derive(Debug, serde::Deserialize)]
#[allow(dead_code)]
struct Claims {
    sub: String,
    email: String,
    exp: i64,
}
