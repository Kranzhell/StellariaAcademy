//! Contratos de administración de cuentas de usuario.
//!
//! La cuenta se crea para un empleado existente (Directorado): el rol RBAC no
//! se elige aquí, se deriva de `employees.employee_type` al iniciar sesión.

use chrono::{DateTime, Utc};
use loco_rs::model::query::PaginationQuery;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::models::{
    _entities::{sea_orm_active_enums::UserStatus, users},
    users::{self as user_rules, RegisterParams},
};

/// Payload de `POST /api/v1/users`: habilita el acceso de un empleado.
#[derive(Debug, Deserialize)]
pub struct CreateUserRequest {
    pub employee_id: Uuid,
    pub username: String,
    pub email: String,
    pub password: String,
}

impl CreateUserRequest {
    /// Aplica la misma normalización y validación de alias, email y
    /// contraseña que `/auth/bootstrap`.
    ///
    /// # Errors
    ///
    /// Mensaje listo para `400 validation_error`.
    pub fn validate(&self) -> Result<(), String> {
        user_rules::validate_register_params(&RegisterParams {
            username: self.username.clone(),
            email: self.email.clone(),
            password: self.password.clone(),
        })
    }
}

/// Payload de `POST /api/v1/users/{id}/reset-password`.
#[derive(Debug, Deserialize)]
pub struct ResetUserPasswordRequest {
    pub password: String,
}

impl ResetUserPasswordRequest {
    /// # Errors
    ///
    /// Mensaje listo para `400 validation_error`.
    pub fn validate(&self) -> Result<(), String> {
        user_rules::validate_password(&self.password)
    }
}

/// Query string de `GET /api/v1/users`: filtro opcional por empleado +
/// paginación Loco.
#[derive(Debug, Deserialize)]
pub struct ListUsersQuery {
    pub employee_id: Option<Uuid>,
    #[serde(flatten)]
    pub pagination: PaginationQuery,
}

/// Cuenta de acceso expuesta por la API (nunca incluye `password_hash`).
#[derive(Debug, Serialize)]
pub struct UserResponse {
    pub user_id: Uuid,
    pub username: String,
    pub email: String,
    pub status: String,
    pub employee_id: Option<Uuid>,
    pub created_at: DateTime<Utc>,
}

impl UserResponse {
    #[must_use]
    pub fn new(user: &users::Model) -> Self {
        Self {
            user_id: user.id,
            username: user.username.clone(),
            email: user.email.clone(),
            status: status_to_str(user.status).to_string(),
            employee_id: user.employee_id,
            created_at: user.created_at.with_timezone(&Utc),
        }
    }
}

impl From<&users::Model> for UserResponse {
    fn from(user: &users::Model) -> Self {
        Self::new(user)
    }
}

impl From<users::Model> for UserResponse {
    fn from(user: users::Model) -> Self {
        Self::new(&user)
    }
}

fn status_to_str(status: UserStatus) -> &'static str {
    match status {
        UserStatus::Active => "active",
        UserStatus::Inactive => "inactive",
        UserStatus::Blocked => "blocked",
    }
}
