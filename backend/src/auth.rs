//! Claims tipados del JWT.
//!
//! Extractor de Fase 0: lee `sub`, `email`, `role` y `employee_id` desde el
//! token firmado por el servidor. El `sub` es el UUID del usuario (columna
//! `users.id`), y los claims adicionales viajan en el mapa de Loco.
//!
//! Además verifica en base de datos si el cambio de contraseña está pendiente.
//! El flag NO viaja en el JWT: si Dirección resetea la clave mientras el
//! usuario tiene otra pestaña abierta, el token antiguo debe dejar de servir
//! de inmediato. Loco registra las rutas con su prefijo completo
//! (`/api/v1/...`) directamente en axum, así que `parts.uri.path()` es la ruta
//! real solicitada y basta con compararla junto al método HTTP.

use axum::extract::{FromRef, FromRequestParts};
use axum::http::request::Parts;
use base64::{Engine as _, engine::general_purpose::STANDARD};
use loco_rs::{model::ModelError, prelude::*};
use serde::{Deserialize, Serialize};

use crate::models::users;
use uuid::Uuid;
/// Verifica en arranque que el secreto JWT sea utilizable: base64 estándar
/// (el mismo motor que usa Loco) y al menos 32 bytes ya decodificados.
///
/// Sin esta comprobación un secreto mal copiado solo falla en el primer
/// `login`, con un `500` que no explica la causa.
///
/// # Errors
///
/// `loco_rs::Error::Message` cuando el valor no es base64 o es demasiado corto.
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

/// Claims tipados de una request autenticada.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AuthClaims {
    /// UUID del usuario (`users.id`).
    pub sub: Uuid,
    /// Alias de acceso del usuario (`users.username`). Opcional para no
    /// invalidar tokens emitidos antes de la migración a `username`.
    pub username: Option<String>,
    /// Email del usuario.
    pub email: String,
    /// Rol RBAC derivado de `employees.employee_type`
    /// (`director`, `coordinator`, `teacher`, `administrative`).
    pub role: String,
    /// Empleado vinculado. El bootstrap siempre lo crea; se conserva nullable
    /// por compatibilidad del contrato del JWT.
    pub employee_id: Option<Uuid>,
}

impl AuthClaims {
    /// Convierte los claims crudos de Loco en `AuthClaims`.
    ///
    /// # Errors
    ///
    /// Cuando `sub` no es un UUID o faltan `email`/`role`.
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

/// Extractor autenticado con claims tipados.
///
/// Uso: `async fn handler(user: CurrentUser, State(ctx): State<AppContext>)`.
pub struct CurrentUser(pub AuthClaims);

impl<S> FromRequestParts<S> for CurrentUser
where
    AppContext: FromRef<S>,
    S: Send + Sync,
{
    type Rejection = Error;

    async fn from_request_parts(parts: &mut Parts, state: &S) -> Result<Self, Self::Rejection> {
        let jwt = auth::JWT::from_request_parts(parts, state).await?;
        let claims = AuthClaims::from_user_claims(&jwt.claims)?;

        // Blindaje real: se consulta la BD en cada request autenticado. Solo
        // se exceptúan el propio cambio de contraseña y la lectura del perfil,
        // necesarios para llegar a la pantalla y completar el flujo.
        let ctx = AppContext::from_ref(state);
        let must_change = match users::Model::must_change_password(&ctx.db, claims.sub).await {
            Ok(flag) => flag,
            Err(ModelError::EntityNotFound) => return Err(crate::errors::invalid_token()),
            Err(err) => return Err(err.into()),
        };
        if must_change && !is_password_change_exempt(parts) {
            return Err(crate::errors::password_change_required());
        }

        Ok(Self(claims))
    }
}

/// Whitelist exacta (método + ruta) mientras el cambio está pendiente.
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
