use chrono::NaiveDate;
use sea_orm::entity::prelude::DateTimeWithTimeZone;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::core::pagination::PaginationParams;

// ── Evaluations ────────────────────────────────────────────────────────

#[derive(Debug, Deserialize)]
pub struct CreateEvaluationRequest {
    pub course_subject_id: Uuid,
    pub term_id: Uuid,
    pub teacher_assignment_id: Option<Uuid>,
    pub evaluation_number: i32,
    pub title: String,
    pub description: Option<String>,
    pub weight_percentage: Option<f64>,
    pub due_on: Option<NaiveDate>,
    /// `"draft"`, `"published"`, `"closed"` o `"cancelled"`. Default `"draft"`.
    pub status: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct EvaluationResponse {
    pub id: Uuid,
    pub course_subject_id: Uuid,
    pub term_id: Uuid,
    pub teacher_assignment_id: Option<Uuid>,
    pub evaluation_number: i32,
    pub title: String,
    pub description: Option<String>,
    pub status: String,
    pub weight_percentage: Option<String>,
    pub due_on: Option<NaiveDate>,
    pub published_at: Option<DateTimeWithTimeZone>,
    pub closed_at: Option<DateTimeWithTimeZone>,
    pub created_at: DateTimeWithTimeZone,
    pub updated_at: DateTimeWithTimeZone,
    pub course_subject: Option<CourseSubjectEvalSummary>,
    pub term: Option<TermEvalSummary>,
}

#[derive(Debug, Serialize)]
pub struct CourseSubjectEvalSummary {
    pub id: Uuid,
    pub course_id: Uuid,
    pub subject_id: Uuid,
}

#[derive(Debug, Serialize)]
pub struct TermEvalSummary {
    pub id: Uuid,
    pub term_number: i16,
    pub name: Option<String>,
}

#[derive(Debug, Default, Deserialize)]
pub struct ListEvaluationsQuery {
    #[serde(flatten)]
    pub pagination: PaginationParams,
    pub course_subject_id: Option<Uuid>,
    pub term_id: Option<Uuid>,
    pub status: Option<String>,
}

// ── Term subject results ──────────────────────────────────────────────

// ── Student evaluation grades ──────────────────────────────────────────

#[derive(Debug, Deserialize)]
pub struct CreateGradeRequest {
    pub enrollment_id: Uuid,
    pub course_subject_id: Uuid,
    pub evaluation_id: Uuid,
    pub graded_by_employee_id: Option<Uuid>,
    pub quantitative_grade: Option<f64>,
    pub qualitative_grade: Option<String>,
    pub observation: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct SupersedeGradeRequest {
    pub quantitative_grade: Option<f64>,
    pub qualitative_grade: Option<String>,
    pub observation: Option<String>,
    pub graded_by_employee_id: Option<Uuid>,
    pub reason: String,
}

#[derive(Debug, Serialize)]
pub struct GradeResponse {
    pub id: Uuid,
    pub enrollment_id: Uuid,
    pub course_subject_id: Uuid,
    pub evaluation_id: Uuid,
    pub graded_by_employee_id: Option<Uuid>,
    pub quantitative_grade: Option<String>,
    pub qualitative_grade: Option<String>,
    pub observation: Option<String>,
    pub graded_at: DateTimeWithTimeZone,
    pub voided_at: Option<DateTimeWithTimeZone>,
    pub voided_by_employee_id: Option<Uuid>,
    pub void_reason: Option<String>,
    pub supersedes_grade_id: Option<Uuid>,
    pub evaluation: Option<EvaluationSummaryForGrade>,
    /// `true` cuando esta nota es visible para el solicitante únicamente
    /// porque es docente-guía del curso del estudiante, no porque imparta
    /// la materia (`course_subject_id` está en `homeroom_only_course_subject_ids`
    /// del `TeacherScope`). `false` para superusuarios, administrativos o
    /// docentes cuya materia impartida la incluye en `base_course_subject_ids`.
    /// Ver ADR-0010 §D5-bis.3.
    pub via_homeroom_view: bool,
}

#[derive(Debug, Serialize)]
pub struct EvaluationSummaryForGrade {
    pub id: Uuid,
    pub title: String,
    pub evaluation_number: i32,
}

#[derive(Debug, Default, Deserialize)]
pub struct ListGradesQuery {
    #[serde(flatten)]
    pub pagination: PaginationParams,
    pub enrollment_id: Option<Uuid>,
    pub evaluation_id: Option<Uuid>,
    pub course_subject_id: Option<Uuid>,
}

// ── Term subject results ──────────────────────────────────────────────

#[derive(Debug, Deserialize)]
pub struct CreateTermResultRequest {
    pub enrollment_id: Uuid,
    pub course_subject_id: Uuid,
    pub term_id: Uuid,
    pub quantitative_final: Option<f64>,
    pub qualitative_final: Option<String>,
    pub closed_by_employee_id: Option<Uuid>,
}

#[derive(Debug, Serialize)]
pub struct TermResultResponse {
    pub id: Uuid,
    pub enrollment_id: Uuid,
    pub course_subject_id: Uuid,
    pub term_id: Uuid,
    pub quantitative_final: Option<String>,
    pub qualitative_final: Option<String>,
    pub calculated_at: DateTimeWithTimeZone,
    pub closed_at: Option<DateTimeWithTimeZone>,
    pub closed_by_employee_id: Option<Uuid>,
    pub enrollment: Option<EnrollmentSummaryForResult>,
    pub course_subject: Option<CourseSubjectEvalSummary>,
    pub term: Option<TermEvalSummary>,
    /// `true` cuando este resultado es visible para el solicitante únicamente
    /// porque es docente-guía del curso del estudiante, no porque imparta la
    /// materia (`course_subject_id` está en `homeroom_only_course_subject_ids`
    /// del `TeacherScope`). Ver ADR-0010 §D5-bis.3.
    pub via_homeroom_view: bool,
}

#[derive(Debug, Serialize)]
pub struct EnrollmentSummaryForResult {
    pub id: Uuid,
    pub student_id: Uuid,
}

#[derive(Debug, Default, Deserialize)]
pub struct ListTermResultsQuery {
    #[serde(flatten)]
    pub pagination: PaginationParams,
    pub enrollment_id: Option<Uuid>,
    pub course_subject_id: Option<Uuid>,
    pub term_id: Option<Uuid>,
}

// ── Academic audit logs (escritura) ────────────────────────────────────

#[derive(Debug)]
pub struct AuditEntry<'a> {
    pub actor_user_id: Option<Uuid>,
    pub actor_employee_id: Option<Uuid>,
    pub entity_table: &'a str,
    pub entity_id: Uuid,
    pub action: &'a str,
    pub before_data: Option<serde_json::Value>,
    pub after_data: Option<serde_json::Value>,
    pub reason: Option<&'a str>,
}

// ── Gradebook (matriz agregada) ───────────────────────────────────────

/// Summary enriquecido de `course_subject` para la grilla del gradebook
/// y el endpoint `my-scope`. Incluye el nombre legible de la materia y
/// del curso, además de la escala y la etapa, para que el cliente
/// renderice el picker sin pedir joins adicionales.
#[derive(Debug, Serialize)]
pub struct CourseSubjectGradebookSummary {
    pub id: Uuid,
    pub course_id: Uuid,
    pub subject_id: Uuid,
    pub course_section: String,
    pub subject_name: String,
    /// `"quantitative_1_20"`, `"qualitative_letters_a_e"` o
    /// `"qualitative_descriptive_ebra"` (string canónico). String en
    /// vez de `GradingScaleType` para que la serialización JSON use el
    /// `string_value` del enum (el `DeriveActiveEnum` de SeaORM sólo
    /// controla el round-trip DB, no el wire).
    pub grading_scale: String,
    /// `"preschool"`, `"primary"` o `"high_school"`.
    pub course_stage: String,
}

/// Resumen de un enrollment para la columna "estudiante" de la grilla
/// del gradebook. `student_first_names` / `student_last_names` /
/// `student_code` son `Option` porque la fuente (`people`,
/// `students`) puede no tenerlos en algún corner case de seed.
#[derive(Debug, Serialize)]
pub struct GradebookEnrollmentSummary {
    pub id: Uuid,
    pub student_id: Uuid,
    pub student_code: Option<String>,
    pub student_first_names: Option<String>,
    pub student_last_names: Option<String>,
    pub status: String,
}

/// Query params para `GET /api/v1/grading/gradebook`.
#[derive(Debug, Deserialize)]
pub struct GradebookQuery {
    pub course_subject_id: Uuid,
    pub term_id: Uuid,
}

/// Respuesta agregada del gradebook. Devuelve todo lo necesario para
/// renderizar la matriz `(evaluaciones × estudiantes)` en una sola
/// carga. Cierra el N+1 que tendría el cliente si compusiera la
/// matriz con tres llamadas separadas. Ver ADR-0011 y
/// `docs/proposals/0005-gradebook-entry-surface.md`.
#[derive(Debug, Serialize)]
pub struct GradebookResponse {
    pub course_subject: CourseSubjectGradebookSummary,
    pub term: TermEvalSummary,
    pub evaluations: Vec<EvaluationResponse>,
    pub enrollments: Vec<GradebookEnrollmentSummary>,
    pub grades: Vec<GradeResponse>,
    pub term_result: Option<TermResultResponse>,
}

/// Respuesta del endpoint `GET /api/v1/grading/my-scope`. Lista los
/// `course_subjects` que el solicitante tiene en su `TeacherScope`
/// (base + homeroom-view) en el año escolar activo, junto con los
/// lapsos disponibles por cada uno. El campo `stages` agregado es lo
/// que el banner stage-aware del home consume para decidir el copy.
#[derive(Debug, Serialize)]
pub struct MyScopeResponse {
    /// Etapas presentes en el alcance del docente (e.g.
    /// `["preschool", "primary"]`). Strings en vez de `AcademicStage`
    /// para que el wire use el `string_value`.
    pub stages: Vec<String>,
    pub course_subjects: Vec<MyScopeCourseSubject>,
}

#[derive(Debug, Serialize)]
pub struct MyScopeCourseSubject {
    pub id: Uuid,
    pub course_id: Uuid,
    pub course_section: String,
    pub subject_id: Uuid,
    pub subject_name: String,
    pub grading_scale: String,
    pub course_stage: String,
    pub available_terms: Vec<TermEvalSummary>,
}
