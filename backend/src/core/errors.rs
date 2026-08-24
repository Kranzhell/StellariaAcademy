use axum::{
    Json,
    http::StatusCode,
    response::{IntoResponse, Response},
};
use sea_orm::{DbErr, RuntimeErr};
use serde_json::json;

#[derive(thiserror::Error, Debug)]
pub enum AppError {
    #[error("A user already exists. Bootstrap is no longer available.")]
    BootstrapDone,

    #[error("Email already registered")]
    EmailTaken,

    #[error("Invalid credentials")]
    InvalidCredentials,

    #[error("User is not active")]
    InactiveUser,

    #[error("Insufficient permissions")]
    Forbidden,

    #[error("Resource not found")]
    NotFound,

    #[error("Validation error: {0}")]
    Validation(String),

    #[error("Conflict ({code}): {message}")]
    Conflict { code: &'static str, message: String },

    /// A domain-level rule violated by the request payload. Used when
    /// the frontend should not normally be able to reach the state
    /// (e.g. `scale_mismatch`: a teacher sends a quantitative grade
    /// against a course_subject whose `grading_scale` is qualitative).
    /// Maps to 400 with a stable `code` so the UI can show a localized
    /// message.
    #[error("Business rule violated ({code}): {message}")]
    BusinessRule { code: &'static str, message: String },

    /// The user is authenticated but the requested operation is
    /// rejected by a specific business rule that is not RBAC. Examples:
    /// `evaluation_not_published` (a docente tries to write a grade
    /// against an evaluation that is not in `published` status),
    /// `forbidden_homeroom_only` (a docente tries to write against a
    /// course_subject they only see via homeroom-view). Maps to 403
    /// with a stable `code`.
    #[error("Operation rejected ({code}): {message}")]
    RuleViolation { code: &'static str, message: String },

    #[error("Database error: {0}")]
    Db(#[from] DbErr),

    #[error("Configuration error: {0}")]
    Config(String),

    #[error("Internal error: {0}")]
    Internal(String),
}

impl IntoResponse for AppError {
    fn into_response(self) -> Response {
        let (status, code, public_message): (StatusCode, &'static str, String) = match &self {
            AppError::BootstrapDone => (
                StatusCode::CONFLICT,
                "bootstrap_done",
                "Bootstrap is no longer available.".into(),
            ),
            AppError::EmailTaken => (
                StatusCode::CONFLICT,
                "email_taken",
                "Email already registered.".into(),
            ),
            AppError::InvalidCredentials => (
                StatusCode::UNAUTHORIZED,
                "invalid_credentials",
                "Invalid credentials.".into(),
            ),
            AppError::InactiveUser => (
                StatusCode::FORBIDDEN,
                "inactive_user",
                "User is not active.".into(),
            ),
            AppError::Forbidden => (
                StatusCode::FORBIDDEN,
                "forbidden",
                "Insufficient permissions.".into(),
            ),
            AppError::NotFound => (
                StatusCode::NOT_FOUND,
                "not_found",
                "Resource not found.".into(),
            ),
            AppError::Validation(msg) => (StatusCode::BAD_REQUEST, "validation_error", msg.clone()),
            AppError::Conflict { code, message } => (StatusCode::CONFLICT, code, message.clone()),
            AppError::BusinessRule { code, message } => {
                (StatusCode::BAD_REQUEST, code, message.clone())
            }
            AppError::RuleViolation { code, message } => {
                (StatusCode::FORBIDDEN, code, message.clone())
            }
            AppError::Db(e) => {
                tracing::error!(error = %e, "database error");
                (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "internal_error",
                    "Internal error.".into(),
                )
            }
            AppError::Config(msg) => {
                tracing::error!(error = %msg, "configuration error");
                (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "config_error",
                    "Configuration error.".into(),
                )
            }
            AppError::Internal(msg) => {
                tracing::error!(error = %msg, "internal error");
                (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "internal_error",
                    "Internal error.".into(),
                )
            }
        };

        let body = Json(json!({
            "error": code,
            "message": public_message,
        }));
        (status, body).into_response()
    }
}

/// Detecta si un `DbErr` corresponde a una violación de unicidad (SQLSTATE 23505).
pub fn is_unique_violation(err: &DbErr) -> bool {
    let sqlx_err = match err {
        DbErr::Query(RuntimeErr::SqlxError(e)) | DbErr::Exec(RuntimeErr::SqlxError(e)) => e,
        _ => return false,
    };
    if let sqlx::Error::Database(db_err) = sqlx_err.as_ref() {
        return db_err.is_unique_violation();
    }
    false
}

/// Detecta si un `DbErr` corresponde a una violación de exclusión GiST (SQLSTATE 23P01).
pub fn is_exclusion_violation(err: &DbErr) -> bool {
    let sqlx_err = match err {
        DbErr::Query(RuntimeErr::SqlxError(e)) | DbErr::Exec(RuntimeErr::SqlxError(e)) => e,
        _ => return false,
    };
    if let sqlx::Error::Database(db_err) = sqlx_err.as_ref() {
        return db_err.code().as_deref() == Some("23P01");
    }
    false
}

/// Extrae el nombre de la constraint violada desde un `DbErr`, si está disponible.
pub fn constraint_name(err: &DbErr) -> Option<&str> {
    let sqlx_err = match err {
        DbErr::Query(RuntimeErr::SqlxError(e)) | DbErr::Exec(RuntimeErr::SqlxError(e)) => e,
        _ => return None,
    };
    if let sqlx::Error::Database(db_err) = sqlx_err.as_ref() {
        return db_err.constraint();
    }
    None
}
