use chrono::{TimeDelta, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::core::errors::AppError;
use crate::core::state::JwtKeys;

pub const DEFAULT_EXPIRATION_HOURS: i64 = 24;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Claims {
    pub sub: String,
    pub email: String,
    pub exp: i64,
    pub iat: i64,
}

impl Claims {
    pub fn new(user_id: Uuid, email: &str, expiration_hours: i64) -> Self {
        let now = Utc::now();
        let exp = now + TimeDelta::hours(expiration_hours);
        Self {
            sub: user_id.to_string(),
            email: email.to_string(),
            exp: exp.timestamp(),
            iat: now.timestamp(),
        }
    }

    pub fn user_id(&self) -> Result<Uuid, AppError> {
        Uuid::parse_str(&self.sub).map_err(|_| AppError::InvalidCredentials)
    }
}

pub fn encode_token(claims: &Claims, keys: &JwtKeys) -> Result<String, AppError> {
    jsonwebtoken::encode(
        &jsonwebtoken::Header::new(jsonwebtoken::Algorithm::HS256),
        claims,
        keys.encoding(),
    )
    .map_err(|e| AppError::Internal(format!("jwt encode: {e}")))
}

pub fn decode_token(token: &str, keys: &JwtKeys) -> Result<Claims, AppError> {
    let mut validation = jsonwebtoken::Validation::new(jsonwebtoken::Algorithm::HS256);
    validation.set_required_spec_claims(&["exp", "sub"]);
    validation.validate_exp = true;
    validation.leeway = 30;

    let data = jsonwebtoken::decode::<Claims>(token, keys.decoding(), &validation)
        .map_err(|_| AppError::InvalidCredentials)?;
    Ok(data.claims)
}
