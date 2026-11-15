//! Contratos del cierre anual por materia y de la reparación.
//!
//! El cálculo por régimen y la máquina de estados de la reparación viven en
//! `services/grading/{annual,remediation}.rs`. Los decimales viajan como texto
//! con 2 decimales; `final_grade` es el entero `CEIL` de la definitiva anual.

use chrono::NaiveDate;
use loco_rs::model::query::PaginationQuery;
use sea_orm::entity::prelude::DateTimeWithTimeZone;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::models::annual_subject_results;
use crate::views::enrollments::{EnrollmentCourseSummary, EnrollmentStudentSummary};
use crate::views::grading::{
    GradingContextIdentity, annual_status_to_str, decimal_string, final_letter_to_str,
};

/// Resumen de una fila de `annual_subject_results`.
#[derive(Debug, Serialize)]
pub struct AnnualResultSummary {
    pub id: Uuid,
    pub enrollment_id: Uuid,
    pub course_subject_id: Uuid,
    pub status: String,
    pub regular_grade: Option<String>,
    pub final_grade: Option<i16>,
    pub final_letter: Option<String>,
    pub remediation_grade: Option<String>,
    pub remediation_date: Option<NaiveDate>,
    pub remediation_notes: Option<String>,
    pub calculated_at: DateTimeWithTimeZone,
    pub closed_at: Option<DateTimeWithTimeZone>,
    pub closed_by_employee_id: Option<Uuid>,
    /// Estudiante de la matrícula, legible.
    pub student: Option<EnrollmentStudentSummary>,
    /// Nombre de la materia del curso.
    pub subject_name: Option<String>,
    /// Régimen de calificación derivado de la etapa del nivel.
    pub grading_regime: Option<String>,
    /// Curso de la materia, con nivel y año legibles.
    pub course: Option<EnrollmentCourseSummary>,
}

impl From<&annual_subject_results::Model> for AnnualResultSummary {
    fn from(model: &annual_subject_results::Model) -> Self {
        Self {
            id: model.id,
            enrollment_id: model.enrollment_id,
            course_subject_id: model.course_subject_id,
            status: annual_status_to_str(model.status).to_string(),
            regular_grade: model.regular_grade.map(decimal_string),
            final_grade: model.final_grade,
            final_letter: model
                .final_letter
                .map(final_letter_to_str)
                .map(str::to_string),
            remediation_grade: model.remediation_grade.map(decimal_string),
            remediation_date: model.remediation_date,
            remediation_notes: model.remediation_notes.clone(),
            calculated_at: model.calculated_at,
            closed_at: model.closed_at,
            closed_by_employee_id: model.closed_by_employee_id,
            student: None,
            subject_name: None,
            grading_regime: None,
            course: None,
        }
    }
}

impl AnnualResultSummary {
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

/// Resultado anual con la marca de acceso `via_homeroom_view`.
#[derive(Debug, Serialize)]
pub struct AnnualResultResponse {
    #[serde(flatten)]
    pub summary: AnnualResultSummary,
    pub via_homeroom_view: bool,
}

impl AnnualResultResponse {
    #[must_use]
    pub fn from_parts(model: &annual_subject_results::Model, via_homeroom_view: bool) -> Self {
        Self {
            summary: AnnualResultSummary::from(model),
            via_homeroom_view,
        }
    }

    /// Embebe la identidad legible del estudiante y el contexto de la materia.
    pub fn attach_identity(
        &mut self,
        student: Option<EnrollmentStudentSummary>,
        context: &GradingContextIdentity,
    ) {
        self.summary.attach_identity(student, context);
    }
}

/// Resumen del cierre anual: filas escritas y estudiantes omitidos.
#[derive(Debug, Serialize)]
pub struct AnnualCalculationResponse {
    pub calculated: u64,
    pub skipped: u64,
}

/// Query string de `GET /api/v1/course-subjects/{id}/annual-results`.
#[derive(Debug, Deserialize)]
pub struct ListAnnualResultsQuery {
    pub enrollment_id: Option<Uuid>,
    #[serde(flatten)]
    pub pagination: PaginationQuery,
}
