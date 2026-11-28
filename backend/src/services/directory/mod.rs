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
use sea_orm::{
    ColumnTrait, Condition, ConnectionTrait, DbErr, EntityTrait, QueryFilter, RuntimeErr,
    entity::prelude::DateTimeWithTimeZone,
};
use uuid::Uuid;

use crate::{
    errors,
    models::{
        _entities::sea_orm_active_enums::{EnrollmentStatus, SchoolYearStatus},
        courses, enrollments, people as people_model, school_years,
    },
    views::directory::PersonInput,
};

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

/// Condición de estado de matrícula para lecturas del directorio (ADR-0025).
///
/// En año abierto (o sin filtro de año) se mantiene `active` para no filtrar
/// cohortes pasadas en las listas operativas. Si el año consultado ya está
/// `closed`, se usa el conjunto histórico (`active`/`promoted`/`repeating`/
/// `graduated`) para que un estudiante promovido siga siendo visible.
#[must_use]
fn enrollment_status_condition(historical: bool) -> Condition {
    if historical {
        enrollments::reportable_status_condition()
    } else {
        Condition::any().add(enrollments::Column::Status.eq(EnrollmentStatus::Active))
    }
}

/// Condición por año escolar explícito en la consulta.
///
/// # Errors
///
/// Cuando falla la consulta del año.
pub(crate) async fn enrollment_status_condition_for_year(
    db: &impl ConnectionTrait,
    school_year_id: Option<Uuid>,
) -> Result<Condition> {
    let Some(year_id) = school_year_id else {
        return Ok(enrollment_status_condition(false));
    };
    let historical = school_years::Entity::find_by_id(year_id)
        .one(db)
        .await?
        .is_some_and(|year| year.status == SchoolYearStatus::Closed);
    Ok(enrollment_status_condition(historical))
}

/// Condición por el conjunto de cursos visibles (alcance docente).
///
/// # Errors
///
/// Cuando falla alguna de las dos consultas.
pub(crate) async fn enrollment_status_condition_for_courses(
    db: &impl ConnectionTrait,
    course_ids: &[Uuid],
) -> Result<Condition> {
    if course_ids.is_empty() {
        return Ok(enrollment_status_condition(false));
    }
    let year_ids: Vec<Uuid> = courses::Entity::find()
        .filter(courses::Column::Id.is_in(course_ids.to_vec()))
        .all(db)
        .await?
        .into_iter()
        .map(|course| course.school_year_id)
        .collect();
    let historical = school_years::Entity::find()
        .filter(school_years::Column::Id.is_in(year_ids))
        .filter(school_years::Column::Status.eq(SchoolYearStatus::Closed))
        .one(db)
        .await?
        .is_some();
    Ok(enrollment_status_condition(historical))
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
