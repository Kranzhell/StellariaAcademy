//! Contratos de horarios: aulas y bloques semanales.
//!
//! `school_year_id` y `teacher_employee_id` **no** se reciben en el payload:
//! se derivan del curso y de la asignación docente, igual que las matrículas
//! derivan su año desde el curso. La validación de forma vive aquí; la
//! anti-solape transaccional vive en `services/scheduling/slots.rs`.

use chrono::NaiveTime;
use loco_rs::model::query::PaginationQuery;
use sea_orm::entity::prelude::DateTimeWithTimeZone;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::models::_entities::{
    academic_terms, classrooms, course_subjects, people, schedule_slots, school_years, subjects,
    teacher_assignments,
};
use crate::views::enrollments::{
    EnrollmentCourseSummary, SchoolYearSummary, teacher_role_to_str, teacher_status_to_str,
};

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
    /// Búsqueda parcial por código o nombre del aula.
    pub q: Option<String>,
    #[serde(flatten)]
    pub pagination: PaginationQuery,
}

// =============================================================================
// Bloques horarios
// =============================================================================

/// Payload de `POST /api/v1/schedule-slots`.
///
/// `school_year_id` y `teacher_employee_id` se derivan del curso y de la
/// asignación docente.
#[derive(Debug, Deserialize)]
pub struct CreateScheduleSlotRequest {
    pub term_id: Option<Uuid>,
    pub course_id: Uuid,
    pub course_subject_id: Uuid,
    pub teacher_assignment_id: Uuid,
    pub classroom_id: Option<Uuid>,
    pub day_of_week: i16,
    pub starts_at: NaiveTime,
    pub ends_at: NaiveTime,
}

impl CreateScheduleSlotRequest {
    /// Valida la forma del payload de bloque horario.
    ///
    /// # Errors
    ///
    /// Mensaje listo para `400 validation_error`.
    pub fn validate(&self) -> Result<(), String> {
        validate_day_of_week(self.day_of_week)?;
        validate_time_range(self.starts_at, self.ends_at)
    }
}

/// Payload de `PATCH /api/v1/schedule-slots/{id}`.
///
/// Solo se editan la franja, el día, el lapso y el aula. Cambiar de curso,
/// materia o asignación docente exige borrar y crear otro bloque.
#[derive(Debug, Default, Deserialize)]
pub struct UpdateScheduleSlotRequest {
    #[serde(default, deserialize_with = "deserialize_optional_uuid")]
    pub term_id: Option<Option<Uuid>>,
    #[serde(default, deserialize_with = "deserialize_optional_uuid")]
    pub classroom_id: Option<Option<Uuid>>,
    pub day_of_week: Option<i16>,
    pub starts_at: Option<NaiveTime>,
    pub ends_at: Option<NaiveTime>,
}

impl UpdateScheduleSlotRequest {
    /// Valida que haya al menos un campo y la forma de los presentes.
    ///
    /// La relación entre `starts_at` y `ends_at` se valida en el servicio,
    /// porque cualquiera de los dos puede venir solo y se combina con el
    /// valor vigente.
    ///
    /// # Errors
    ///
    /// Mensaje listo para `400 validation_error`.
    pub fn validate(&self) -> Result<(), String> {
        if self.term_id.is_none()
            && self.classroom_id.is_none()
            && self.day_of_week.is_none()
            && self.starts_at.is_none()
            && self.ends_at.is_none()
        {
            return Err("at least one field must be provided".to_string());
        }
        if let Some(day_of_week) = self.day_of_week {
            validate_day_of_week(day_of_week)?;
        }
        Ok(())
    }
}

#[derive(Debug, Serialize)]
pub struct TermSummary {
    pub id: Uuid,
    pub term_number: i16,
    pub name: Option<String>,
}

impl From<&academic_terms::Model> for TermSummary {
    fn from(model: &academic_terms::Model) -> Self {
        Self {
            id: model.id,
            term_number: model.term_number,
            name: model.name.clone(),
        }
    }
}

#[derive(Debug, Serialize)]
pub struct CourseSubjectSlotSummary {
    pub id: Uuid,
    pub course_id: Uuid,
    pub subject_id: Uuid,
    pub subject_name: Option<String>,
}

impl CourseSubjectSlotSummary {
    #[must_use]
    pub fn from_parts(model: &course_subjects::Model, subject: Option<&subjects::Model>) -> Self {
        Self {
            id: model.id,
            course_id: model.course_id,
            subject_id: model.subject_id,
            subject_name: subject.map(|subject| subject.name.clone()),
        }
    }
}

#[derive(Debug, Serialize)]
pub struct TeacherAssignmentSlotSummary {
    pub id: Uuid,
    pub course_subject_id: Uuid,
    pub employee_id: Uuid,
    pub role: String,
    pub status: String,
    pub first_names: Option<String>,
    pub last_names: Option<String>,
}

impl TeacherAssignmentSlotSummary {
    #[must_use]
    pub fn from_parts(model: &teacher_assignments::Model, person: Option<&people::Model>) -> Self {
        Self {
            id: model.id,
            course_subject_id: model.course_subject_id,
            employee_id: model.employee_id,
            role: teacher_role_to_str(model.role).to_string(),
            status: teacher_status_to_str(model.status).to_string(),
            first_names: person.map(|person| person.first_names.clone()),
            last_names: person.map(|person| person.last_names.clone()),
        }
    }
}

#[derive(Debug, Serialize)]
pub struct ClassroomSummary {
    pub id: Uuid,
    pub code: String,
    pub name: Option<String>,
}

impl From<&classrooms::Model> for ClassroomSummary {
    fn from(model: &classrooms::Model) -> Self {
        Self {
            id: model.id,
            code: model.code.clone(),
            name: model.name.clone(),
        }
    }
}

/// Relaciones cargadas para armar la respuesta de un bloque.
#[derive(Debug, Default)]
pub struct SlotRelations<'a> {
    pub school_year: Option<&'a school_years::Model>,
    pub term: Option<&'a academic_terms::Model>,
    /// Curso ya resumido con su nivel y año legibles.
    pub course: Option<EnrollmentCourseSummary>,
    pub course_subject: Option<&'a course_subjects::Model>,
    pub subject: Option<&'a subjects::Model>,
    pub teacher_assignment: Option<&'a teacher_assignments::Model>,
    pub employee_person: Option<&'a people::Model>,
    pub classroom: Option<&'a classrooms::Model>,
}

#[derive(Debug, Serialize)]
pub struct ScheduleSlotResponse {
    pub id: Uuid,
    pub school_year_id: Uuid,
    pub term_id: Option<Uuid>,
    pub course_id: Uuid,
    pub course_subject_id: Uuid,
    pub teacher_assignment_id: Uuid,
    /// Derivado de la asignación docente; nunca se recibe en el payload.
    pub teacher_employee_id: Uuid,
    pub classroom_id: Option<Uuid>,
    pub day_of_week: i16,
    pub starts_at: NaiveTime,
    pub ends_at: NaiveTime,
    pub created_at: DateTimeWithTimeZone,
    pub updated_at: DateTimeWithTimeZone,
    pub school_year: Option<SchoolYearSummary>,
    pub term: Option<TermSummary>,
    pub course: Option<EnrollmentCourseSummary>,
    pub course_subject: Option<CourseSubjectSlotSummary>,
    pub teacher_assignment: Option<TeacherAssignmentSlotSummary>,
    pub classroom: Option<ClassroomSummary>,
}

impl ScheduleSlotResponse {
    #[must_use]
    pub fn from_parts(slot: &schedule_slots::Model, relations: SlotRelations<'_>) -> Self {
        Self {
            id: slot.id,
            school_year_id: slot.school_year_id,
            term_id: slot.term_id,
            course_id: slot.course_id,
            course_subject_id: slot.course_subject_id,
            teacher_assignment_id: slot.teacher_assignment_id,
            teacher_employee_id: slot.teacher_employee_id,
            classroom_id: slot.classroom_id,
            day_of_week: slot.day_of_week,
            starts_at: slot.starts_at,
            ends_at: slot.ends_at,
            created_at: slot.created_at,
            updated_at: slot.updated_at,
            school_year: relations.school_year.map(SchoolYearSummary::from),
            term: relations.term.map(TermSummary::from),
            course: relations.course,
            course_subject: relations.course_subject.map(|course_subject| {
                CourseSubjectSlotSummary::from_parts(course_subject, relations.subject)
            }),
            teacher_assignment: relations.teacher_assignment.map(|assignment| {
                TeacherAssignmentSlotSummary::from_parts(assignment, relations.employee_person)
            }),
            classroom: relations.classroom.map(ClassroomSummary::from),
        }
    }
}

/// Query string de `GET /api/v1/schedule-slots`.
#[derive(Debug, Deserialize)]
pub struct ListScheduleSlotsQuery {
    pub school_year_id: Option<Uuid>,
    pub term_id: Option<Uuid>,
    pub course_id: Option<Uuid>,
    pub teacher_employee_id: Option<Uuid>,
    pub classroom_id: Option<Uuid>,
    pub day_of_week: Option<i16>,
    /// Búsqueda parcial por materia, nivel/sección, aula o docente.
    pub q: Option<String>,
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

fn validate_day_of_week(day_of_week: i16) -> Result<(), String> {
    if !(1..=7).contains(&day_of_week) {
        return Err("day_of_week must be between 1 and 7".to_string());
    }
    Ok(())
}

fn validate_time_range(starts_at: NaiveTime, ends_at: NaiveTime) -> Result<(), String> {
    if starts_at >= ends_at {
        return Err("starts_at must be earlier than ends_at".to_string());
    }
    Ok(())
}

/// Distingue `null` (borrar) de ausente (conservar) en un campo UUID opcional.
fn deserialize_optional_uuid<'de, D>(deserializer: D) -> Result<Option<Option<Uuid>>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    Option::<Uuid>::deserialize(deserializer).map(Some)
}

/// Distingue `null` (borrar) de ausente (conservar) en un campo de texto
/// opcional.
fn deserialize_optional_string<'de, D>(deserializer: D) -> Result<Option<Option<String>>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    Option::<String>::deserialize(deserializer).map(Some)
}
