use chrono::{DateTime, Duration, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::{
    models::{
        _entities::users,
        users::{self as user_rules, RegisterParams},
    },
    views::directory::{validate_document_pair, validate_names},
};

// =============================================================================
// DTOs de entrada
// =============================================================================
// (`LoginParams` vivía en `models/users.rs`; la forma y su validación son
// contrato HTTP, no persistencia.)
// =============================================================================

/// Credenciales de login. `identifier` acepta email o `username`.
#[derive(Debug, Deserialize, Serialize)]
pub struct LoginParams {
    pub identifier: String,
    pub password: String,
}

/// Payload de `POST /api/v1/auth/bootstrap` (Director de facto).
///
/// El bootstrap crea en una sola transacción la persona, el empleado
/// (`employee_type = 'director'`) y el usuario ya vinculado por `employee_id`:
/// el Director nace completo y no existe estado intermedio pre-wizard.
#[derive(Debug, Deserialize, Serialize)]
pub struct BootstrapParams {
    pub username: String,
    pub email: String,
    pub password: String,
    pub first_names: String,
    pub last_names: String,
    pub document_type: Option<String>,
    pub document_number: Option<String>,
}

impl BootstrapParams {
    /// Valida la forma del alias, el email, la contraseña, el nombre legal y el
    /// par de documento.
    ///
    /// # Errors
    ///
    /// Mensaje listo para `400 validation_error`.
    pub fn validate(&self) -> Result<(), String> {
        user_rules::validate_register_params(&RegisterParams {
            username: self.username.clone(),
            email: self.email.clone(),
            password: self.password.clone(),
        })?;
        validate_names(&self.first_names, &self.last_names)?;
        validate_document_pair(
            self.document_type.as_deref(),
            self.document_number.as_deref(),
        )
    }
}

/// Payload de `POST /api/v1/auth/forgot`.
#[derive(Debug, Deserialize, Serialize)]
pub struct ForgotParams {
    pub email: String,
}

/// Payload de `POST /api/v1/auth/reset`.
#[derive(Debug, Deserialize, Serialize)]
pub struct ResetParams {
    pub token: String,
    pub password: String,
}

impl ResetParams {
    /// Valida la longitud de la nueva contraseña.
    ///
    /// # Errors
    ///
    /// Mensaje listo para `400 validation_error`.
    pub fn validate(&self) -> Result<(), String> {
        user_rules::validate_password(&self.password)
    }
}

#[derive(Debug, Deserialize, Serialize)]
pub struct LoginResponse {
    pub token: String,
    /// Instante de expiración del JWT (calculado de `JWT_EXPIRATION_SECONDS`).
    pub expires_at: DateTime<Utc>,
    pub user_id: Uuid,
    pub username: String,
    pub email: String,
    pub role: String,
    pub employee_id: Option<Uuid>,
}

impl LoginResponse {
    #[must_use]
    pub fn new(user: &users::Model, token: &str, role: &str, expiration_seconds: u64) -> Self {
        Self {
            token: token.to_owned(),
            expires_at: Utc::now() + Duration::seconds(expiration_seconds as i64),
            user_id: user.id,
            username: user.username.clone(),
            email: user.email.clone(),
            role: role.to_owned(),
            employee_id: user.employee_id,
        }
    }
}

#[derive(Debug, Deserialize, Serialize)]
pub struct CurrentResponse {
    pub user_id: Uuid,
    pub username: String,
    pub email: String,
    pub role: String,
    pub employee_id: Option<Uuid>,
}

impl CurrentResponse {
    #[must_use]
    pub fn new(user: &users::Model, role: &str) -> Self {
        Self {
            user_id: user.id,
            username: user.username.clone(),
            email: user.email.clone(),
            role: role.to_owned(),
            employee_id: user.employee_id,
        }
    }
}

/// Respuesta del bootstrap (201). No incluye token: el cliente inicia sesión
/// explícitamente después de crear la cuenta del Director de facto.
#[derive(Debug, Deserialize, Serialize)]
pub struct BootstrapResponse {
    pub user_id: Uuid,
    pub username: String,
    pub email: String,
    pub role: String,
    pub employee_id: Option<Uuid>,
}

impl BootstrapResponse {
    #[must_use]
    pub fn new(user: &users::Model, role: &str) -> Self {
        Self {
            user_id: user.id,
            username: user.username.clone(),
            email: user.email.clone(),
            role: role.to_owned(),
            employee_id: user.employee_id,
        }
    }
}
