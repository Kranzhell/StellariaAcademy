
use axum::http::StatusCode;
use loco_rs::controller::ErrorDetail;
use loco_rs::prelude::*;

#[must_use]
pub fn custom(status: StatusCode, code: &str, message: impl Into<String>) -> Error {
    Error::CustomError(status, ErrorDetail::new(code, message.into()))
}

#[must_use]
pub fn validation_error(message: impl Into<String>) -> Error {
    custom(StatusCode::BAD_REQUEST, "validation_error", message)
}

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

#[must_use]
pub fn invalid_credentials() -> Error {
    custom(
        StatusCode::UNAUTHORIZED,
        "invalid_credentials",
        "Invalid credentials",
    )
}

#[must_use]
pub fn invalid_token() -> Error {
    custom(
        StatusCode::UNAUTHORIZED,
        "invalid_token",
        "Invalid or expired token",
    )
}

#[must_use]
pub fn too_many_requests() -> Error {
    custom(
        StatusCode::TOO_MANY_REQUESTS,
        "too_many_requests",
        "Demasiados intentos fallidos. Espera unos minutos antes de volver a intentarlo.",
    )
}

#[must_use]
pub fn inactive_user() -> Error {
    custom(
        StatusCode::FORBIDDEN,
        "inactive_user",
        "User account is not active",
    )
}

#[must_use]
pub fn password_change_required() -> Error {
    custom(
        StatusCode::FORBIDDEN,
        "password_change_required",
        "You must change your password before continuing",
    )
}

#[must_use]
pub fn forbidden() -> Error {
    custom(
        StatusCode::FORBIDDEN,
        "forbidden",
        "You do not have permission to perform this action",
    )
}

#[must_use]
pub fn not_found_error(message: impl Into<String>) -> Error {
    custom(StatusCode::NOT_FOUND, "not_found", message)
}

#[must_use]
pub fn bootstrap_done() -> Error {
    custom(
        StatusCode::CONFLICT,
        "bootstrap_done",
        "Bootstrap has already been completed",
    )
}

#[must_use]
pub fn bootstrap_disabled() -> Error {
    custom(
        StatusCode::FORBIDDEN,
        "bootstrap_disabled",
        "Bootstrap is disabled for this deployment",
    )
}

#[must_use]
pub fn email_taken() -> Error {
    custom(
        StatusCode::CONFLICT,
        "email_taken",
        "Email is already registered",
    )
}

#[must_use]
pub fn username_taken() -> Error {
    custom(
        StatusCode::CONFLICT,
        "username_taken",
        "Username is already registered",
    )
}

#[must_use]
pub fn course_no_active_enrollments() -> Error {
    custom(
        StatusCode::CONFLICT,
        "course_no_active_enrollments",
        "The course has no active enrollments",
    )
}

#[must_use]
pub fn business_rule(code: &str, message: impl Into<String>) -> Error {
    custom(StatusCode::BAD_REQUEST, code, message)
}

#[must_use]
pub fn business_conflict(code: &str, message: impl Into<String>) -> Error {
    custom(StatusCode::CONFLICT, code, message)
}

#[must_use]
pub fn evaluation_has_grades() -> Error {
    custom(
        StatusCode::CONFLICT,
        "evaluation_has_grades",
        "The evaluation already has grades and cannot be deleted",
    )
}

#[must_use]
pub fn academic_level_inactive() -> Error {
    custom(
        StatusCode::CONFLICT,
        "academic_level_inactive",
        "Academic level is not active",
    )
}

#[must_use]
pub fn teacher_already_assigned_in_year() -> Error {
    custom(
        StatusCode::CONFLICT,
        "teacher_already_assigned_in_year",
        "The teacher already has an exclusive assignment in this school year",
    )
}

#[must_use]
pub fn specialty_already_assigned_in_year() -> Error {
    custom(
        StatusCode::CONFLICT,
        "specialty_already_assigned_in_year",
        "This specialty subject already has an assigned specialist in the school year",
    )
}

#[must_use]
pub fn subject_not_specialty() -> Error {
    custom(
        StatusCode::CONFLICT,
        "subject_not_specialty",
        "The subject is not a specialty subject",
    )
}

#[must_use]
pub fn internal_error() -> Error {
    Error::InternalServerError
}
