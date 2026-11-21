//! Servicios del directorio.
//!
//! Cada submódulo cubre un caso de uso (`people`, `employees`, `students`,
//! `guardians`, `links`) y recibe `AppContext`; no conocen extractores HTTP ni
//! `StatusCode`. Aquí viven los helpers compartidos: normalización, traducción
//! de violaciones de índices únicos y resolución de persona existente/nueva.

pub mod employees;
pub mod employees_full;
pub mod guardians;
pub mod links;
pub mod people;
pub mod students;
pub mod students_full;

use loco_rs::prelude::*;
use sea_orm::{DbErr, RuntimeErr, entity::prelude::DateTimeWithTimeZone};
use uuid::Uuid;

use crate::{errors, models::people as people_model, views::directory::PersonInput};

/// Traduce una violación de índice único a un `409` de negocio estable.
///
/// Si el error de base no corresponde a `constraint`, se devuelve el error
/// original para que Loco lo renderice como `500`.
#[must_use]
pub(crate) fn map_unique_violation(
    err: DbErr,
    constraint: &str,
    code: &str,
    message: impl Into<String>,
) -> Error {
    if unique_violation_constraint(&err) == Some(constraint) {
        errors::business_conflict(code, message)
    } else {
        err.into()
    }
}

/// Extrae el nombre de la constraint violada de un `DbErr` de PostgreSQL.
#[must_use]
pub(crate) fn unique_violation_constraint(err: &DbErr) -> Option<&str> {
    let runtime = match err {
        DbErr::Exec(runtime) | DbErr::Query(runtime) | DbErr::Conn(runtime) => runtime,
        _ => return None,
    };
    let RuntimeErr::SqlxError(sqlx_error) = runtime else {
        return None;
    };
    match sqlx_error.as_ref() {
        sea_orm::sqlx::Error::Database(database_error) => database_error.constraint(),
        _ => None,
    }
}

/// Recorta un texto opcional y convierte la cadena vacía en `None`.
#[must_use]
pub(crate) fn trimmed_opt(value: &Option<String>) -> Option<String> {
    value.as_deref().and_then(trimmed_text)
}

/// Recorta un texto y convierte la cadena vacía en `None`.
#[must_use]
pub(crate) fn trimmed_text(value: &str) -> Option<String> {
    let trimmed = value.trim();
    (!trimmed.is_empty()).then(|| trimmed.to_string())
}

/// Resuelve la persona de una creación de rol: reutiliza `person_id` o crea la
/// persona anidada dentro de la misma transacción.
///
/// # Errors
///
/// `404` si la persona existente no está activa; `400` si faltan ambos campos;
/// `409 person_document_taken` si el documento ya existe.
pub(crate) async fn resolve_or_create_person(
    txn: &sea_orm::DatabaseTransaction,
    person_id: Option<Uuid>,
    person: Option<&PersonInput>,
    now: DateTimeWithTimeZone,
) -> Result<Uuid> {
    if let Some(person_id) = person_id {
        let existing = people_model::Model::find_active_by_id(txn, person_id).await?;
        return Ok(existing.id);
    }

    let input = person
        .ok_or_else(|| errors::validation_error("either person_id or person must be provided"))?;
    let created = people::create_in_txn(txn, input, now).await?;
    Ok(created.id)
}
