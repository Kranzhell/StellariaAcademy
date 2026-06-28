use chrono::{TimeDelta, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::core::errors::AppError;
use crate::core::state::JwtKeys;

pub const DEFAULT_EXPIRATION_HOURS: i64 = 8;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Claims {
    pub sub: String,
    pub email: String,
    pub role: String,
    pub iss: String,
    pub aud: String,
    pub iat: i64,
    pub nbf: i64,
    pub exp: i64,
    pub jti: String,
}

impl Claims {
    pub fn new(
        user_id: Uuid,
        email: &str,
        role: &str,
        issuer: &str,
        audience: &str,
        expiration_hours: i64,
    ) -> Self {
        let now = Utc::now();
        let exp = now + TimeDelta::hours(expiration_hours);
        Self {
            sub: user_id.to_string(),
            email: email.to_string(),
            role: role.to_string(),
            iss: issuer.to_string(),
            aud: audience.to_string(),
            iat: now.timestamp(),
            nbf: now.timestamp(),
            exp: exp.timestamp(),
            jti: Uuid::new_v4().to_string(),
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
    validation.set_required_spec_claims(&["exp", "sub", "iss", "aud", "nbf"]);
    validation.validate_exp = true;
    validation.set_issuer(&[keys.issuer()]);
    validation.set_audience(&[keys.audience()]);
    validation.leeway = 30;

    let data = jsonwebtoken::decode::<Claims>(token, keys.decoding(), &validation)
        .map_err(|_| AppError::InvalidCredentials)?;
    Ok(data.claims)
}
