//! Contratos de resultados de lapso: cierre y listado.

use loco_rs::model::query::PaginationQuery;
use sea_orm::entity::prelude::DateTimeWithTimeZone;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::models::academic_terms;
use crate::models::term_subject_results;
use crate::views::grading::{TermEvaluationSummary, decimal_string, qualitative_ebra_to_str};

/// Entrada del cierre de lapso de Preescolar: resumen descriptivo por
/// estudiante.
#[derive(Debug, Deserialize)]
pub struct TermResultEntry {
    pub enrollment_id: Uuid,
    pub descriptive_summary: String,
}

/// Payload de `POST /api/v1/course-subjects/{id}/terms/{term_id}/results/calculate`.
///
/// En Preescolar es obligatorio enviar al menos un resumen descriptivo; en
/// Primaria y Bachillerato el cierre se calcula automáticamente y no admite
/// `results` (la base solo guarda un tipo de valor por fila).
#[derive(Debug, Default, Deserialize)]
pub struct CalculateTermResultsRequest {
    #[serde(default)]
    pub results: Vec<TermResultEntry>,
}

impl CalculateTermResultsRequest {
    /// Valida los resúmenes descriptivos enviados.
    ///
    /// # Errors
    ///
    /// Mensaje listo para `400 validation_error`.
    pub fn validate(&self) -> Result<(), String> {
        let mut seen = std::collections::HashSet::new();
        for entry in &self.results {
            let summary = entry.descriptive_summary.trim();
            if summary.is_empty() || summary.chars().count() > 2000 {
                return Err("descriptive_summary must be between 1 and 2000 characters".to_string());
            }
            if !seen.insert(entry.enrollment_id) {
                return Err("enrollment_id is duplicated in results".to_string());
            }
        }
        Ok(())
    }
}

#[derive(Debug, Serialize)]
pub struct TermResultResponse {
    pub id: Uuid,
    pub enrollment_id: Uuid,
    pub course_subject_id: Uuid,
    pub term_id: Uuid,
    pub quantitative_final: Option<String>,
    pub qualitative_ebra: Option<String>,
    pub descriptive_summary: Option<String>,
    pub calculated_at: DateTimeWithTimeZone,
    pub closed_at: Option<DateTimeWithTimeZone>,
    pub closed_by_employee_id: Option<Uuid>,
    pub term: Option<TermEvaluationSummary>,
    pub via_homeroom_view: bool,
}

impl TermResultResponse {
    #[must_use]
    pub fn from_parts(
        model: &term_subject_results::Model,
        term: Option<&academic_terms::Model>,
        via_homeroom_view: bool,
    ) -> Self {
        Self {
            id: model.id,
            enrollment_id: model.enrollment_id,
            course_subject_id: model.course_subject_id,
            term_id: model.term_id,
            quantitative_final: model.quantitative_final.map(decimal_string),
            qualitative_ebra: model
                .qualitative_ebra
                .map(qualitative_ebra_to_str)
                .map(str::to_string),
            descriptive_summary: model.descriptive_summary.clone(),
            calculated_at: model.calculated_at,
            closed_at: model.closed_at,
            closed_by_employee_id: model.closed_by_employee_id,
            term: term.map(TermEvaluationSummary::from),
            via_homeroom_view,
        }
    }
}

/// Query string de `GET /api/v1/course-subjects/{id}/term-results`.
#[derive(Debug, Deserialize)]
pub struct ListTermResultsQuery {
    pub term_id: Option<Uuid>,
    #[serde(flatten)]
    pub pagination: PaginationQuery,
}

/// Resumen del cierre de lapso: filas escritas y estudiantes omitidos.
#[derive(Debug, Serialize)]
pub struct TermCalculationResponse {
    pub calculated: u64,
    pub skipped: u64,
}
