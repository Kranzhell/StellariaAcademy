//! Contratos de notas: carga, anulación y listados.

use loco_rs::model::query::PaginationQuery;
use sea_orm::entity::prelude::DateTimeWithTimeZone;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::models::{evaluations, student_evaluation_grades};
use crate::views::enrollments::{EnrollmentCourseSummary, EnrollmentStudentSummary};
use crate::views::grading::{
    GradingContextIdentity, TermEvaluationSummary, decimal_string, descriptive_progress_to_str,
    evaluation_status_to_str, parse_descriptive_progress, parse_qualitative_ebra,
    qualitative_ebra_to_str,
};

/// Payload de `PUT /api/v1/evaluations/{id}/grades/{enrollment_id}`.
///
/// Exactamente uno de los tres tipos de calificación debe venir, según el
/// régimen de la etapa.
#[derive(Debug, Deserialize)]
pub struct GradeRequest {
    pub quantitative_grade: Option<f64>,
    pub qualitative_ebra: Option<String>,
    pub descriptive_progress: Option<String>,
    pub observation: Option<String>,
    /// Motivo de la corrección cuando el `PUT` sustituye una nota vigente.
    /// Se persiste en `void_reason` de la fila reemplazada y en
    /// `academic_audit_logs.reason`.
    pub reason: Option<String>,
}

impl GradeRequest {
    /// Valida la forma del payload (tipo único, rango y enums).
    ///
    /// # Errors
    ///
    /// Mensaje listo para `400 validation_error`.
    pub fn validate(&self) -> Result<(), String> {
        let count = usize::from(self.quantitative_grade.is_some())
            + usize::from(self.qualitative_ebra.is_some())
            + usize::from(self.descriptive_progress.is_some());
        if count != 1 {
            return Err(
                "exactly one of quantitative_grade, qualitative_ebra or descriptive_progress is required"
                    .to_string(),
            );
        }
        if let Some(grade) = self.quantitative_grade
            && !(1.0..=20.0).contains(&grade)
        {
            return Err("quantitative_grade must be between 1.00 and 20.00".to_string());
        }
        if let Some(letter) = self.qualitative_ebra.as_deref() {
            parse_qualitative_ebra(letter)?;
        }
        if let Some(progress) = self.descriptive_progress.as_deref() {
            parse_descriptive_progress(progress)?;
        }
        if let Some(observation) = self.observation.as_deref()
            && observation.chars().count() > 2000
        {
            return Err("observation must be at most 2000 characters".to_string());
        }
        if let Some(reason) = self.reason.as_deref() {
            let reason = reason.trim();
            if reason.is_empty() || reason.chars().count() > 500 {
                return Err("reason must be between 1 and 500 characters".to_string());
            }
        }
        Ok(())
    }
}

/// Payload de `POST /api/v1/evaluations/{id}/grades/{enrollment_id}/void`.
#[derive(Debug, Deserialize)]
pub struct VoidGradeRequest {
    pub void_reason: String,
}

impl VoidGradeRequest {
    /// Valida el motivo de anulación.
    ///
    /// # Errors
    ///
    /// Mensaje listo para `400 validation_error`.
    pub fn validate(&self) -> Result<(), String> {
        let reason = self.void_reason.trim();
        if reason.is_empty() || reason.chars().count() > 500 {
            return Err("void_reason must be between 1 and 500 characters".to_string());
        }
        Ok(())
    }
}

#[derive(Debug, Serialize)]
pub struct EvaluationGradeSummary {
    pub id: Uuid,
    pub title: String,
    pub evaluation_number: i32,
    pub term_id: Uuid,
    pub status: String,
}

impl From<&evaluations::Model> for EvaluationGradeSummary {
    fn from(model: &evaluations::Model) -> Self {
        Self {
            id: model.id,
            title: model.title.clone(),
            evaluation_number: model.evaluation_number,
            term_id: model.term_id,
            status: evaluation_status_to_str(model.status).to_string(),
        }
    }
}

#[derive(Debug, Serialize)]
pub struct GradeResponse {
    pub id: Uuid,
    pub enrollment_id: Uuid,
    pub course_subject_id: Uuid,
    pub evaluation_id: Uuid,
    pub graded_by_employee_id: Option<Uuid>,
    pub quantitative_grade: Option<String>,
    pub qualitative_ebra: Option<String>,
    pub descriptive_progress: Option<String>,
    pub observation: Option<String>,
    pub graded_at: DateTimeWithTimeZone,
    pub voided_at: Option<DateTimeWithTimeZone>,
    pub voided_by_employee_id: Option<Uuid>,
    pub void_reason: Option<String>,
    pub supersedes_grade_id: Option<Uuid>,
    pub evaluation: Option<EvaluationGradeSummary>,
    /// Lapso de la evaluación, legible.
    pub term: Option<TermEvaluationSummary>,
    /// Estudiante de la matrícula, legible.
    pub student: Option<EnrollmentStudentSummary>,
    /// Nombre de la materia del curso.
    pub subject_name: Option<String>,
    /// Régimen de calificación derivado de la etapa del nivel.
    pub grading_regime: Option<String>,
    /// Curso de la materia, con nivel y año legibles.
    pub course: Option<EnrollmentCourseSummary>,
    pub via_homeroom_view: bool,
}

impl GradeResponse {
    #[must_use]
    pub fn from_parts(
        model: &student_evaluation_grades::Model,
        evaluation: Option<&evaluations::Model>,
        via_homeroom_view: bool,
    ) -> Self {
        Self {
            id: model.id,
            enrollment_id: model.enrollment_id,
            course_subject_id: model.course_subject_id,
            evaluation_id: model.evaluation_id,
            graded_by_employee_id: model.graded_by_employee_id,
            quantitative_grade: model.quantitative_grade.map(decimal_string),
            qualitative_ebra: model
                .qualitative_ebra
                .map(qualitative_ebra_to_str)
                .map(str::to_string),
            descriptive_progress: model
                .descriptive_progress
                .map(descriptive_progress_to_str)
                .map(str::to_string),
            observation: model.observation.clone(),
            graded_at: model.graded_at,
            voided_at: model.voided_at,
            voided_by_employee_id: model.voided_by_employee_id,
            void_reason: model.void_reason.clone(),
            supersedes_grade_id: model.supersedes_grade_id,
            evaluation: evaluation.map(EvaluationGradeSummary::from),
            term: None,
            student: None,
            subject_name: None,
            grading_regime: None,
            course: None,
            via_homeroom_view,
        }
    }

    /// Embebe la identidad legible del estudiante y el contexto de la materia.
    pub fn attach_identity(
        &mut self,
        student: Option<EnrollmentStudentSummary>,
        context: &GradingContextIdentity,
    ) {
        self.student = student;
        self.subject_name = context.subject_name.clone();
        self.grading_regime = context.grading_regime.clone();
        self.course = context.course.clone();
    }
}

/// Query string de listados de notas.
#[derive(Debug, Deserialize)]
pub struct ListGradesQuery {
    pub evaluation_id: Option<Uuid>,
    pub enrollment_id: Option<Uuid>,
    pub term_id: Option<Uuid>,
    #[serde(default)]
    pub include_voided: bool,
    #[serde(flatten)]
    pub pagination: PaginationQuery,
}
