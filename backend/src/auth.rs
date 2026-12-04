
use axum::extract::{FromRef, FromRequestParts};
use axum::http::request::Parts;
use base64::{Engine as _, engine::general_purpose::STANDARD};
use loco_rs::prelude::*;
use serde::{Deserialize, Serialize};

use crate::services::identity::auth as auth_service;
use uuid::Uuid;
pub fn validate_jwt_secret(secret: &str) -> Result<()> {
    let decoded = STANDARD
        .decode(secret)
        .map_err(|_| Error::Message("JWT_SECRET no es base64 estándar válido".to_owned()))?;
    if decoded.len() < 32 {
        return Err(Error::Message(format!(
            "JWT_SECRET debe decodificar a al menos 32 bytes (tiene {})",
            decoded.len()
        )));
    }
    Ok(())
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AuthClaims {
    pub sub: Uuid,
    pub username: Option<String>,
    pub email: String,
    pub role: String,
    pub employee_id: Option<Uuid>,
}

impl AuthClaims {
    pub fn from_user_claims(claims: &loco_rs::auth::jwt::UserClaims) -> Result<Self> {
        let sub = Uuid::parse_str(&claims.pid).map_err(|_| crate::errors::invalid_token())?;

        let username = claims
            .claims
            .get("username")
            .and_then(serde_json::Value::as_str)
            .map(ToString::to_string);

        let email = claims
            .claims
            .get("email")
            .and_then(serde_json::Value::as_str)
            .ok_or_else(crate::errors::invalid_token)?
            .to_string();

        let role = claims
            .claims
            .get("role")
            .and_then(serde_json::Value::as_str)
            .ok_or_else(crate::errors::invalid_token)?
            .to_string();

        let employee_id = claims
            .claims
            .get("employee_id")
            .and_then(serde_json::Value::as_str)
            .and_then(|raw| Uuid::parse_str(raw).ok());

        Ok(Self {
            sub,
            username,
            email,
            role,
            employee_id,
        })
    }
}

pub struct CurrentUser(pub AuthClaims);

impl<S> FromRequestParts<S> for CurrentUser
where
    AppContext: FromRef<S>,
    S: Send + Sync,
{
    type Rejection = Error;

    async fn from_request_parts(parts: &mut Parts, state: &S) -> Result<Self, Self::Rejection> {
        let jwt = auth::JWT::from_request_parts(parts, state).await?;
        let mut claims = AuthClaims::from_user_claims(&jwt.claims)?;

        let ctx = AppContext::from_ref(state);
        let identity = auth_service::live_identity(&ctx.db, claims.sub).await?;
        if identity.must_change_password && !is_password_change_exempt(parts) {
            return Err(crate::errors::password_change_required());
        }
        claims.role = identity.role.to_string();
        claims.employee_id = identity.employee_id;

        Ok(Self(claims))
    }
}

fn is_password_change_exempt(parts: &Parts) -> bool {
    let path = parts.uri.path();
    (parts.method.as_str() == "POST" && path == "/api/v1/auth/change-password")
        || (parts.method.as_str() == "GET" && path == "/api/v1/auth/current")
}

#[cfg(test)]
mod tests {
    use axum::http::{Method, Request};

    use super::*;

    fn parts(method: Method, uri: &str) -> Parts {
        let request = Request::builder()
            .method(method)
            .uri(uri)
            .body(())
            .expect("request");
        let (parts, _) = request.into_parts();
        parts
    }

    #[test]
    fn jwt_secret_validation_accepts_a_32_byte_base64_secret() {
        let secret = STANDARD.encode([7_u8; 32]);
        assert!(validate_jwt_secret(&secret).is_ok());
    }

    #[test]
    fn jwt_secret_validation_rejects_invalid_or_short_secrets() {
        assert!(validate_jwt_secret("no-es-base64!").is_err());
        assert!(validate_jwt_secret(&STANDARD.encode([7_u8; 16])).is_err());
    }

    #[test]
    fn password_change_whitelist_is_exact_method_and_full_path() {
        assert!(is_password_change_exempt(&parts(
            Method::POST,
            "/api/v1/auth/change-password"
        )));
        assert!(is_password_change_exempt(&parts(
            Method::GET,
            "/api/v1/auth/current"
        )));
        // Método distinto o ruta sin el prefijo completo no exceptúan.
        assert!(!is_password_change_exempt(&parts(
            Method::GET,
            "/api/v1/auth/change-password"
        )));
        assert!(!is_password_change_exempt(&parts(
            Method::POST,
            "/api/v1/auth/current"
        )));
        assert!(!is_password_change_exempt(&parts(
            Method::GET,
            "/auth/current"
        )));
        assert!(!is_password_change_exempt(&parts(
            Method::GET,
            "/api/v1/users"
        )));
    }
}
