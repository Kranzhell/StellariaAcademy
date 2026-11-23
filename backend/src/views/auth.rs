use chrono::{DateTime, Duration, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::{
    models::{
        _entities::{employees, people, users},
        users::{self as user_rules, RegisterParams},
    },
    views::directory::{
        document_type_to_str, employee_type_to_str, validate_document_pair, validate_names,
    },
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
/// el Director nace completo y no existe estado intermedio.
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

/// Payload de `POST /api/v1/auth/change-password`.
///
/// La contraseña actual se verifica en el servicio: una credencial incorrecta
/// responde `400 invalid_current_password` (nunca `401`, para que el
/// interceptor de sesión del frontend no cierre la sesión del usuario).
#[derive(Debug, Deserialize, Serialize)]
pub struct ChangePasswordRequest {
    pub current_password: String,
    pub new_password: String,
}

impl ChangePasswordRequest {
    /// Valida la nueva contraseña con la misma regla de Bootstrap/registro.
    ///
    /// # Errors
    ///
    /// Mensaje listo para `400 validation_error`.
    pub fn validate(&self) -> Result<(), String> {
        user_rules::validate_password(&self.new_password)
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
    /// La sesión es válida, pero la API sigue bloqueada hasta que el usuario
    /// cambie su contraseña temporal.
    pub must_change_password: bool,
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
            must_change_password: user.must_change_password,
        }
    }
}

/// Contexto público para el asistente de configuración del frontend.
///
/// Solo expone booleanos y metadatos del encabezado del plantel: nunca
/// secreto de SMTP ni bytes del logo (ese se sirve por `/public-logo`).
#[derive(Debug, Deserialize, Serialize)]
pub struct PublicContextResponse {
    pub initialized: bool,
    pub smtp_configured: bool,
    pub school_name: Option<String>,
    pub logo_etag: Option<String>,
    pub logo_url: Option<String>,
    pub setup_available: bool,
}

impl PublicContextResponse {
    #[must_use]
    pub fn new(
        initialized: bool,
        smtp_configured: bool,
        school_name: Option<String>,
        logo: Option<(String, String)>,
        setup_available: bool,
    ) -> Self {
        let (logo_etag, logo_url) = logo.unzip();
        Self {
            initialized,
            smtp_configured,
            school_name,
            logo_etag,
            logo_url,
            setup_available,
        }
    }
}

/// Datos del usuario autenticado. Los campos de perfil son aditivos y
/// permanecen `null` cuando el usuario no tiene empleado/persona vinculada.
#[derive(Debug, Deserialize, Serialize)]
pub struct CurrentResponse {
    pub user_id: Uuid,
    pub username: String,
    pub email: String,
    pub role: String,
    pub employee_id: Option<Uuid>,
    pub first_names: Option<String>,
    pub last_names: Option<String>,
    pub document_type: Option<String>,
    pub document_number: Option<String>,
    pub position: Option<String>,
    pub specialty: Option<String>,
    pub employee_type: Option<String>,
    pub must_change_password: bool,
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
            first_names: None,
            last_names: None,
            document_type: None,
            document_number: None,
            position: None,
            specialty: None,
            employee_type: None,
            must_change_password: user.must_change_password,
        }
    }

    /// Completa el perfil resolviendo `users.employee_id → employees → people`.
    /// Sin empleado (o sin persona) los campos quedan `None`.
    #[must_use]
    pub fn with_profile(
        mut self,
        person: Option<&people::Model>,
        employee: Option<&employees::Model>,
    ) -> Self {
        if let Some(employee) = employee {
            self.position = employee.position.clone();
            self.specialty = employee.specialty.clone();
            self.employee_type = Some(employee_type_to_str(employee.employee_type).to_string());
        }
        if let Some(person) = person {
            self.first_names = Some(person.first_names.clone());
            self.last_names = Some(person.last_names.clone());
            self.document_type = person
                .document_type
                .map(document_type_to_str)
                .map(str::to_string);
            self.document_number = person.document_number.clone();
        }
        self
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
