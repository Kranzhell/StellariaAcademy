//! Contrato de errores de la API.
//!
//! Todas las respuestas de error siguen el `ErrorDetail` de Loco:
//!
//! ```json
//! { "error": "<codigo_estable>", "description": "<mensaje>" }
//! ```
//!
//! Los códigos son estables y los consume el frontend; no se renombran sin
//! actualizar `frontend/` y el seeder.

use axum::http::StatusCode;
use loco_rs::controller::ErrorDetail;
use loco_rs::prelude::*;

/// Construye un error con código estable y status HTTP explícito.
#[must_use]
pub fn custom(status: StatusCode, code: &str, message: impl Into<String>) -> Error {
    Error::CustomError(status, ErrorDetail::new(code, message.into()))
}

/// `400 validation_error` — payload inválido.
#[must_use]
pub fn validation_error(message: impl Into<String>) -> Error {
    custom(StatusCode::BAD_REQUEST, "validation_error", message)
}

/// `400 too_many_enrollments` — el curso supera el máximo de boletines por PDF.
#[must_use]
pub fn too_many_enrollments(max: u64) -> Error {
    custom(
        StatusCode::BAD_REQUEST,
        "too_many_enrollments",
        format!(
            "Este curso supera el máximo de {max} boletines por descarga. Usa los parámetros limit y offset para descargarlo por bloques."
        ),
    )
}

/// `401 invalid_credentials` — login con credenciales incorrectas.
#[must_use]
pub fn invalid_credentials() -> Error {
    custom(
        StatusCode::UNAUTHORIZED,
        "invalid_credentials",
        "Invalid credentials",
    )
}

/// `401 invalid_token` — JWT ausente, malformado o vencido.
#[must_use]
pub fn invalid_token() -> Error {
    custom(
        StatusCode::UNAUTHORIZED,
        "invalid_token",
        "Invalid or expired token",
    )
}

/// `429 too_many_requests` — demasiados intentos fallidos de login.
#[must_use]
pub fn too_many_requests() -> Error {
    custom(
        StatusCode::TOO_MANY_REQUESTS,
        "too_many_requests",
        "Demasiados intentos fallidos. Espera unos minutos antes de volver a intentarlo.",
    )
}

/// `403 inactive_user` — la cuenta no está activa.
#[must_use]
pub fn inactive_user() -> Error {
    custom(
        StatusCode::FORBIDDEN,
        "inactive_user",
        "User account is not active",
    )
}

/// `403 password_change_required` — la cuenta debe cambiar su contraseña
/// temporal antes de poder usar cualquier otra ruta autenticada.
#[must_use]
pub fn password_change_required() -> Error {
    custom(
        StatusCode::FORBIDDEN,
        "password_change_required",
        "You must change your password before continuing",
    )
}

/// `403 forbidden` — el rol no tiene el permiso requerido.
#[must_use]
pub fn forbidden() -> Error {
    custom(
        StatusCode::FORBIDDEN,
        "forbidden",
        "You do not have permission to perform this action",
    )
}

/// `404 not_found` — recurso inexistente.
#[must_use]
pub fn not_found_error(message: impl Into<String>) -> Error {
    custom(StatusCode::NOT_FOUND, "not_found", message)
}

/// `409 bootstrap_done` — ya existe al menos un usuario.
#[must_use]
pub fn bootstrap_done() -> Error {
    custom(
        StatusCode::CONFLICT,
        "bootstrap_done",
        "Bootstrap has already been completed",
    )
}

/// `403 bootstrap_disabled` — el alta inicial está cerrada en este despliegue.
#[must_use]
pub fn bootstrap_disabled() -> Error {
    custom(
        StatusCode::FORBIDDEN,
        "bootstrap_disabled",
        "Bootstrap is disabled for this deployment",
    )
}

/// `409 email_taken` — el email ya está registrado.
#[must_use]
pub fn email_taken() -> Error {
    custom(
        StatusCode::CONFLICT,
        "email_taken",
        "Email is already registered",
    )
}

/// `409 username_taken` — el alias de acceso ya está registrado.
#[must_use]
pub fn username_taken() -> Error {
    custom(
        StatusCode::CONFLICT,
        "username_taken",
        "Username is already registered",
    )
}

/// `409 course_no_active_enrollments` — la sección no tiene matrículas activas
/// para generar el boletín por lote.
#[must_use]
pub fn course_no_active_enrollments() -> Error {
    custom(
        StatusCode::CONFLICT,
        "course_no_active_enrollments",
        "The course has no active enrollments",
    )
}

/// `400 <code>` — violación de una regla de negocio.
#[must_use]
pub fn business_rule(code: &str, message: impl Into<String>) -> Error {
    custom(StatusCode::BAD_REQUEST, code, message)
}

/// `409 <code>` — conflicto de negocio (duplicados, estado).
#[must_use]
pub fn business_conflict(code: &str, message: impl Into<String>) -> Error {
    custom(StatusCode::CONFLICT, code, message)
}

/// `409 evaluation_has_grades` — no se puede borrar una evaluación que ya
/// tiene notas (append-only): debe cerrarse o cancelarse en su lugar.
#[must_use]
pub fn evaluation_has_grades() -> Error {
    custom(
        StatusCode::CONFLICT,
        "evaluation_has_grades",
        "The evaluation already has grades and cannot be deleted",
    )
}

/// `409 academic_level_inactive` — el nivel no está habilitado para matrícula.
#[must_use]
pub fn academic_level_inactive() -> Error {
    custom(
        StatusCode::CONFLICT,
        "academic_level_inactive",
        "Academic level is not active",
    )
}

/// `409 teacher_already_assigned_in_year` — el docente ya tiene una dedicación
/// exclusiva en el año escolar (Docente Guía de otro curso o Especialista de
/// otra materia).
#[must_use]
pub fn teacher_already_assigned_in_year() -> Error {
    custom(
        StatusCode::CONFLICT,
        "teacher_already_assigned_in_year",
        "The teacher already has an exclusive assignment in this school year",
    )
}

/// `409 specialty_already_assigned_in_year` — la materia de especialidad ya
/// tiene un especialista titular en el año escolar.
#[must_use]
pub fn specialty_already_assigned_in_year() -> Error {
    custom(
        StatusCode::CONFLICT,
        "specialty_already_assigned_in_year",
        "This specialty subject already has an assigned specialist in the school year",
    )
}

/// `409 subject_not_specialty` — se intentó tratar como especialidad una
/// materia que no lo es.
#[must_use]
pub fn subject_not_specialty() -> Error {
    custom(
        StatusCode::CONFLICT,
        "subject_not_specialty",
        "The subject is not a specialty subject",
    )
}

/// `500 internal_error` — error no expuesto al cliente.
#[must_use]
pub fn internal_error() -> Error {
    Error::InternalServerError
}
