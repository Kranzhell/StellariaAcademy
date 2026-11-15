//! Claims tipados del JWT.
//!
//! Extractor de Fase 0: lee `sub`, `email`, `role` y `employee_id` desde el
//! token firmado por el servidor. El `sub` es el UUID del usuario (columna
//! `users.id`), y los claims adicionales viajan en el mapa de Loco.

use axum::extract::{FromRef, FromRequestParts};
use axum::http::request::Parts;
use loco_rs::prelude::*;
use serde::{Deserialize, Serialize};
use uuid::Uuid;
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
        Ok(Self(AuthClaims::from_user_claims(&jwt.claims)?))
    }
}
