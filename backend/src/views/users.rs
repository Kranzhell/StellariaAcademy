//! Contratos de administración de cuentas de usuario.
//!
//! La cuenta se crea para un empleado existente (Directorado): el rol RBAC no
//! se elige aquí, se deriva de `employees.employee_type` al iniciar sesión.

use chrono::{DateTime, Utc};
use loco_rs::model::query::PaginationQuery;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::models::{
    _entities::{employees, people, sea_orm_active_enums::UserStatus, users},
    users as user_rules,
};

/// Payload de `POST /api/v1/users`: habilita el acceso de un empleado.
/// La contraseña la genera el sistema; Dirección nunca la escribe.
#[derive(Debug, Deserialize)]
pub struct CreateUserRequest {
    pub employee_id: Uuid,
    pub username: String,
    pub email: String,
}

impl CreateUserRequest {
    /// Aplica la misma validación de alias y email que `/auth/bootstrap`.
    ///
    /// # Errors
    ///
    /// Mensaje listo para `400 validation_error`.
    pub fn validate(&self) -> Result<(), String> {
        user_rules::validate_username_email(&self.username, &self.email)
    }
}

/// Respuesta de `POST /api/v1/users`: la cuenta más la clave temporal, que
/// solo se devuelve en esta respuesta (nunca en `GET /users`).
#[derive(Debug, Serialize)]
pub struct CreateUserResponse {
    #[serde(flatten)]
    pub user: UserResponse,
    pub temporary_password: String,
}

/// Respuesta de `POST /api/v1/users/{id}/reset-password`: misma regla de
/// exposición única que en el alta.
#[derive(Debug, Serialize)]
pub struct ResetUserPasswordResponse {
    #[serde(flatten)]
    pub user: UserResponse,
    pub temporary_password: String,
}

/// Query string de `GET /api/v1/users`: filtros opcionales por empleado,
/// búsqueda libre y estado, más paginación Loco.
#[derive(Debug, Deserialize)]
pub struct ListUsersQuery {
    pub employee_id: Option<Uuid>,
    /// Búsqueda parcial case-insensitive por alias, email o nombre del
    /// empleado vinculado (nombre y apellidos de `people`).
    pub q: Option<String>,
    /// `active`, `inactive` o `blocked`.
    pub status: Option<String>,
    #[serde(flatten)]
    pub pagination: PaginationQuery,
}

/// Traduce el filtro `status` recibido por la API al enum de base de datos.
///
/// # Errors
///
/// Cuando el valor no es uno de los estados oficiales.
pub fn parse_status(raw: &str) -> Result<UserStatus, String> {
    match raw.trim().to_lowercase().as_str() {
        "active" => Ok(UserStatus::Active),
        "inactive" => Ok(UserStatus::Inactive),
        "blocked" => Ok(UserStatus::Blocked),
        other => Err(format!(
            "invalid status '{other}' (expected active, inactive or blocked)"
        )),
    }
}

/// Cuenta de acceso expuesta por la API (nunca incluye `password_hash`).
#[derive(Debug, Serialize)]
pub struct UserResponse {
    pub user_id: Uuid,
    pub username: String,
    pub email: String,
    pub status: String,
    pub employee_id: Option<Uuid>,
    /// Nombre legible del empleado vinculado; `null` si la cuenta no tiene
    /// empleado (p. ej. el bootstrap o una cuenta creada sin vínculo).
    pub employee_name: Option<String>,
    /// Rol RBAC derivado de `employees.employee_type`; `null` sin empleado.
    pub role: Option<String>,
    pub created_at: DateTime<Utc>,
    /// El usuario debe cambiar su contraseña antes de usar la API.
    pub must_change_password: bool,
}

impl UserResponse {
    /// Construcción para altas y reset: sin datos de empleado todavía.
    #[must_use]
    pub fn new(user: &users::Model) -> Self {
        Self::from_parts(user, None, None)
    }

    /// Compone la respuesta con la información del empleado y su persona.
    /// `list` y `get` resuelven el vínculo con un `LEFT JOIN` y una consulta
    /// agrupada por ids de la página (cero N+1).
    #[must_use]
    pub fn from_parts(
        user: &users::Model,
        employee: Option<&employees::Model>,
        person: Option<&people::Model>,
    ) -> Self {
        Self {
            user_id: user.id,
            username: user.username.clone(),
            email: user.email.clone(),
            status: status_to_str(user.status).to_string(),
            employee_id: user.employee_id,
            employee_name: person
                .map(|person| format!("{} {}", person.first_names, person.last_names)),
            role: employee.map(|employee| {
                crate::views::directory::employee_type_to_str(employee.employee_type).to_string()
            }),
            created_at: user.created_at.with_timezone(&Utc),
            must_change_password: user.must_change_password,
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
