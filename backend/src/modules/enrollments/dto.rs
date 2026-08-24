use chrono::NaiveDate;
use sea_orm::entity::prelude::DateTimeWithTimeZone;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::core::pagination::PaginationParams;

// ── Subjects ───────────────────────────────────────────────────────────

#[derive(Debug, Deserialize)]
pub struct CreateSubjectRequest {
    /// Código opcional. Si está presente, debe ser único entre subjects activos.
    pub code: Option<String>,
    pub name: String,
    #[serde(default)]
    pub is_specialty: bool,
    pub report_card_order: Option<i32>,
    /// `"quantitative_1_20"`, `"qualitative_letters_a_e"` o
    /// `"qualitative_descriptive_ebra"`. Si se omite, se usa
    /// `quantitative_1_20`.
    pub default_grading_scale: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct SubjectResponse {
    pub id: Uuid,
    pub code: Option<String>,
    pub name: String,
    pub is_specialty: bool,
    pub report_card_order: Option<i32>,
    pub default_grading_scale: String,
    pub created_at: DateTimeWithTimeZone,
    pub updated_at: DateTimeWithTimeZone,
}

#[derive(Debug, Default, Deserialize)]
pub struct ListSubjectsQuery {
    #[serde(flatten)]
    pub pagination: PaginationParams,
    pub is_specialty: Option<bool>,
}

/// PATCH parcial de un subject. Todos los campos son opcionales; el
/// ausente se conserva. `code = None` (ausente) deja el code actual;
/// `code = Some("")` lo borra explícitamente.
#[derive(Debug, Default, Deserialize)]
pub struct PatchSubjectRequest {
    #[serde(default, deserialize_with = "deserialize_optional_string")]
    pub code: Option<Option<String>>,
    pub name: Option<String>,
    pub is_specialty: Option<bool>,
    pub report_card_order: Option<i32>,
    pub default_grading_scale: Option<String>,
}

fn deserialize_optional_string<'de, D>(deserializer: D) -> Result<Option<Option<String>>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    use serde::Deserialize;
    Ok(Some(Option::<String>::deserialize(deserializer)?))
}

// ── Courses ────────────────────────────────────────────────────────────

#[derive(Debug, Deserialize)]
pub struct CreateCourseRequest {
    pub school_year_id: Uuid,
    pub academic_level_id: Uuid,
    pub section: String,
    pub homeroom_teacher_id: Option<Uuid>,
    #[serde(default = "default_capacity")]
    pub max_capacity: i32,
}

fn default_capacity() -> i32 {
    30
}

#[derive(Debug, Serialize)]
pub struct CourseResponse {
    pub id: Uuid,
    pub school_year_id: Uuid,
    pub academic_level_id: Uuid,
    pub section: String,
    pub homeroom_teacher_id: Option<Uuid>,
    pub max_capacity: i32,
    pub created_at: DateTimeWithTimeZone,
    pub updated_at: DateTimeWithTimeZone,
    pub school_year: Option<SchoolYearSummary>,
    pub academic_level: Option<AcademicLevelSummary>,
}

#[derive(Debug, Serialize)]
pub struct SchoolYearSummary {
    pub id: Uuid,
    pub code: String,
    pub name: String,
}

#[derive(Debug, Serialize)]
pub struct AcademicLevelSummary {
    pub id: Uuid,
    pub level_number: i16,
    pub name: String,
    /// Etapa pedagógica del nivel (`"preschool"`, `"primary"`,
    /// `"high_school"`). Aditivo: el campo no estaba en versiones
    /// previas del wire. Permite al cliente derivar la etapa sin tener
    /// que mapear `name` → etapa. Ver ADR-0007 §"Etapas oficiales" y
    /// ADR-0011 §"Decisión".
    pub stage: String,
    /// Escala de calificación por defecto del nivel
    /// (`"quantitative_1_20"`, `"qualitative_letters_a_e"`,
    /// `"qualitative_descriptive_ebra"`). El cliente puede usarla como
    /// hint de UI; la autoridad del `course_subject.grading_scale`
    /// activo es la del `course_subject` concreto, no la del nivel.
    pub default_grading_scale: String,
}

#[derive(Debug, Default, Deserialize)]
pub struct ListCoursesQuery {
    #[serde(flatten)]
    pub pagination: PaginationParams,
    pub school_year_id: Option<Uuid>,
    pub academic_level_id: Option<Uuid>,
    /// Filtra cursos cuyo `homeroom_teacher_id` coincida con el UUID dado.
    /// Si es `None`, el filtro se omite y se devuelven cursos sin importar
    /// el docente-guía (incluyendo cursos sin guía asignado).
    pub homeroom_teacher_id: Option<Uuid>,
}

/// PATCH parcial de un curso. Todos los campos son opcionales; el
/// ausente se conserva. `None` explícito en `homeroom_teacher_id` (o
/// `Some(null)` en JSON) desvincula al docente-guía.
#[derive(Debug, Deserialize)]
pub struct PatchCourseRequest {
    pub section: Option<String>,
    #[serde(default, deserialize_with = "deserialize_optional_uuid")]
    pub homeroom_teacher_id: Option<Option<Uuid>>,
    pub max_capacity: Option<i32>,
}

fn deserialize_optional_uuid<'de, D>(deserializer: D) -> Result<Option<Option<Uuid>>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    use serde::Deserialize;
    Ok(Some(Option::<Uuid>::deserialize(deserializer)?))
}

// ── Course subjects (sub-recurso de courses) ──────────────────────────

#[derive(Debug, Deserialize)]
pub struct CreateCourseSubjectRequest {
    pub subject_id: Uuid,
    pub grading_scale: Option<String>,
    pub weekly_hours: Option<i16>,
    pub report_card_order: Option<i32>,
}

#[derive(Debug, Serialize)]
pub struct CourseSubjectResponse {
    pub id: Uuid,
    pub course_id: Uuid,
    pub subject_id: Uuid,
    pub grading_scale: String,
    pub weekly_hours: i16,
    pub report_card_order: Option<i32>,
    pub created_at: DateTimeWithTimeZone,
    pub updated_at: DateTimeWithTimeZone,
    pub subject: Option<SubjectSummary>,
}

#[derive(Debug, Serialize)]
pub struct SubjectSummary {
    pub id: Uuid,
    pub code: Option<String>,
    pub name: String,
}

#[derive(Debug, Default, Deserialize)]
pub struct ListCourseSubjectsQuery {
    #[serde(flatten)]
    pub pagination: PaginationParams,
}

/// PATCH parcial de un course_subject activo. Todos los campos son
/// opcionales; el ausente se conserva.
#[derive(Debug, Default, Deserialize)]
pub struct PatchCourseSubjectRequest {
    pub grading_scale: Option<String>,
    pub weekly_hours: Option<i16>,
    pub report_card_order: Option<i32>,
}

// ── Teacher assignments ────────────────────────────────────────────────

#[derive(Debug, Deserialize)]
pub struct CreateTeacherAssignmentRequest {
    pub course_subject_id: Uuid,
    pub employee_id: Uuid,
    /// `"primary"`, `"co_teacher"`, `"assistant"` o `"substitute"`. Default
    /// `"primary"`.
    pub role: Option<String>,
    /// `"active"` o `"inactive"`. Default `"active"`.
    pub status: Option<String>,
    pub valid_from: Option<NaiveDate>,
    pub valid_until: Option<NaiveDate>,
    /// 0–100 con dos decimales. Default 100.00.
    pub workload_percentage: Option<f64>,
}

#[derive(Debug, Serialize)]
pub struct TeacherAssignmentResponse {
    pub id: Uuid,
    pub course_subject_id: Uuid,
    pub employee_id: Uuid,
    pub role: String,
    pub status: String,
    pub valid_from: Option<NaiveDate>,
    pub valid_until: Option<NaiveDate>,
    pub workload_percentage: String,
    pub created_at: DateTimeWithTimeZone,
    pub updated_at: DateTimeWithTimeZone,
    pub course_subject: Option<CourseSubjectSummary>,
    pub employee: Option<EmployeeSummary>,
}

#[derive(Debug, Serialize)]
pub struct CourseSubjectSummary {
    pub id: Uuid,
    pub course_id: Uuid,
    pub subject_id: Uuid,
    /// Escala de calificación efectiva del par curso-materia. Aditivo:
    /// el backend es autoridad del invariante (ADR-0011 §D4) y el
    /// cliente puede usarlo para hint de UI; el rechazo `400
    /// scale_mismatch` sigue siendo server-side.
    pub grading_scale: String,
}

#[derive(Debug, Serialize)]
pub struct EmployeeSummary {
    pub id: Uuid,
    pub employee_code: Option<String>,
    pub employee_type: String,
}

#[derive(Debug, Default, Deserialize)]
pub struct ListTeacherAssignmentsQuery {
    #[serde(flatten)]
    pub pagination: PaginationParams,
    pub course_subject_id: Option<Uuid>,
    pub employee_id: Option<Uuid>,
}

/// PATCH parcial de un teacher_assignment activo. Todos los campos son
/// opcionales; el ausente se conserva.
#[derive(Debug, Default, Deserialize)]
pub struct PatchTeacherAssignmentRequest {
    pub role: Option<String>,
    pub status: Option<String>,
    pub valid_from: Option<NaiveDate>,
    pub valid_until: Option<NaiveDate>,
    pub workload_percentage: Option<f64>,
}

// ── Enrollments ────────────────────────────────────────────────────────

#[derive(Debug, Deserialize)]
pub struct CreateEnrollmentRequest {
    pub student_id: Uuid,
    pub school_year_id: Uuid,
    pub course_id: Uuid,
    pub enrollment_date: Option<NaiveDate>,
}

#[derive(Debug, Deserialize)]
pub struct UpdateEnrollmentStatusRequest {
    pub status: String,
    pub withdrawal_date: Option<NaiveDate>,
}

#[derive(Debug, Serialize)]
pub struct EnrollmentResponse {
    pub id: Uuid,
    pub student_id: Uuid,
    pub school_year_id: Uuid,
    pub course_id: Uuid,
    pub status: String,
    pub enrollment_date: NaiveDate,
    pub withdrawal_date: Option<NaiveDate>,
    pub created_at: DateTimeWithTimeZone,
    pub updated_at: DateTimeWithTimeZone,
    pub student: Option<EnrollmentStudentSummary>,
    pub course: Option<EnrollmentCourseSummary>,
}

#[derive(Debug, Serialize)]
pub struct EnrollmentStudentSummary {
    pub id: Uuid,
    pub student_code: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct EnrollmentCourseSummary {
    pub id: Uuid,
    pub section: String,
    pub school_year_id: Uuid,
    pub academic_level_id: Uuid,
}

#[derive(Debug, Default, Deserialize)]
pub struct ListEnrollmentsQuery {
    #[serde(flatten)]
    pub pagination: PaginationParams,
    pub student_id: Option<Uuid>,
    pub school_year_id: Option<Uuid>,
    pub course_id: Option<Uuid>,
    pub status: Option<String>,
}
