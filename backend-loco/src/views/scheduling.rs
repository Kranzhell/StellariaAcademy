//! Contratos de horarios: aulas y bloques semanales.
//!
//! `school_year_id` y `teacher_employee_id` **no** se reciben en el payload:
//! se derivan del curso y de la asignación docente, igual que las matrículas
//! derivan su año desde el curso.

use loco_rs::model::query::PaginationQuery;
use sea_orm::entity::prelude::DateTimeWithTimeZone;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::models::_entities::classrooms;

/// Capacidad por defecto de un aula cuando el payload no la envía.
pub const DEFAULT_CLASSROOM_CAPACITY: i32 = 30;

// =============================================================================
// Aulas
// =============================================================================

/// Payload de `POST /api/v1/classrooms`.
#[derive(Debug, Deserialize)]
pub struct CreateClassroomRequest {
    pub code: String,
    pub name: Option<String>,
    pub capacity: Option<i32>,
}

impl CreateClassroomRequest {
    /// Valida la forma del payload de aula.
    ///
    /// # Errors
    ///
    /// Mensaje listo para `400 validation_error`.
    pub fn validate(&self) -> Result<(), String> {
        validate_classroom_code(&self.code)?;
        if let Some(name) = self.name.as_deref() {
            validate_classroom_name(name)?;
        }
        validate_capacity(self.capacity)
    }
}

/// Payload de `PATCH /api/v1/classrooms/{id}`.
///
/// `name` es tri-estado: ausente conserva, `null` limpia y un texto fija el
/// nombre.
#[derive(Debug, Default, Deserialize)]
pub struct UpdateClassroomRequest {
    pub code: Option<String>,
    #[serde(default, deserialize_with = "deserialize_optional_string")]
    pub name: Option<Option<String>>,
    pub capacity: Option<i32>,
}

impl UpdateClassroomRequest {
    /// Valida que haya al menos un campo y la forma de los presentes.
    ///
    /// # Errors
    ///
    /// Mensaje listo para `400 validation_error`.
    pub fn validate(&self) -> Result<(), String> {
        if self.code.is_none() && self.name.is_none() && self.capacity.is_none() {
            return Err("at least one field must be provided".to_string());
        }
        if let Some(code) = self.code.as_deref() {
            validate_classroom_code(code)?;
        }
        if let Some(Some(name)) = self.name.as_ref() {
            validate_classroom_name(name)?;
        }
        validate_capacity(self.capacity)
    }
}

#[derive(Debug, Serialize)]
pub struct ClassroomResponse {
    pub id: Uuid,
    pub code: String,
    pub name: Option<String>,
    pub capacity: i32,
    pub created_at: DateTimeWithTimeZone,
    pub updated_at: DateTimeWithTimeZone,
}

impl From<&classrooms::Model> for ClassroomResponse {
    fn from(model: &classrooms::Model) -> Self {
        Self {
            id: model.id,
            code: model.code.clone(),
            name: model.name.clone(),
            capacity: model.capacity,
            created_at: model.created_at,
            updated_at: model.updated_at,
        }
    }
}

impl From<classrooms::Model> for ClassroomResponse {
    fn from(model: classrooms::Model) -> Self {
        Self::from(&model)
    }
}

/// Query string de `GET /api/v1/classrooms`.
#[derive(Debug, Deserialize)]
pub struct ListClassroomsQuery {
    #[serde(flatten)]
    pub pagination: PaginationQuery,
}

// =============================================================================
// Validación de forma y helpers de deserialización
// =============================================================================

fn validate_classroom_code(code: &str) -> Result<(), String> {
    let trimmed = code.trim();
    if trimmed.is_empty() || trimmed.chars().count() > 30 {
        return Err("code must be between 1 and 30 characters".to_string());
    }
    Ok(())
}

fn validate_classroom_name(name: &str) -> Result<(), String> {
    if name.trim().chars().count() > 100 {
        return Err("name must be at most 100 characters".to_string());
    }
    Ok(())
}

fn validate_capacity(capacity: Option<i32>) -> Result<(), String> {
    if let Some(capacity) = capacity
        && capacity <= 0
    {
        return Err("capacity must be greater than zero".to_string());
    }
    Ok(())
}

/// Distingue `null` (borrar) de ausente (conservar) en un campo de texto
/// opcional.
fn deserialize_optional_string<'de, D>(deserializer: D) -> Result<Option<Option<String>>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    Option::<String>::deserialize(deserializer).map(Some)
}
