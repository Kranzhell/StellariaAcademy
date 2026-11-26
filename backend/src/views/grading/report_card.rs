//! Contrato del boletín final integral por matrícula.
//!
//! El boletín reúne los 3 lapsos, el resultado anual de cada materia y el
//! literal integral del grado de Primaria. El literal integral se calcula al
//! vuelo: no se persiste.

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::models::_entities::{academic_levels, courses, people, students};
use crate::views::academic_calendar::{regime_to_str, stage_to_str};
use crate::views::grading::{AnnualResultSummary, TermEvaluationSummary, qualitative_ebra_to_str};

/// Parámetros compartidos por los endpoints PDF del boletín.
#[derive(Debug, Deserialize)]
pub struct ReportCardPdfQuery {
    pub term_id: Uuid,
}

/// Máximo de boletines admitidos en una sola descarga por lote.
pub const MAX_BATCH_REPORT_CARDS: u64 = 500;

/// Parámetros del lote de boletines: `offset` exige `limit` y ambos acotan
/// cuántas matrículas se precargan. Sin `limit` se intenta el curso completo,
/// sujeto a [`MAX_BATCH_REPORT_CARDS`].
#[derive(Debug, Deserialize)]
pub struct ReportCardBatchPdfQuery {
    pub term_id: Uuid,
    pub offset: Option<u64>,
    pub limit: Option<u64>,
}

impl ReportCardBatchPdfQuery {
    /// Valida los límites del lote antes de consultar las matrículas.
    ///
    /// # Errors
    ///
    /// Mensaje listo para `400 validation_error`.
    pub fn validate(&self) -> Result<(), String> {
        match self.limit {
            Some(0) => return Err("limit must be greater than zero".to_string()),
            Some(limit) if limit > MAX_BATCH_REPORT_CARDS => {
                return Err(format!("limit must not exceed {MAX_BATCH_REPORT_CARDS}"));
            }
            _ => {}
        }
        if self.offset.is_some() && self.limit.is_none() {
            return Err("offset requires limit".to_string());
        }
        Ok(())
    }
}

#[derive(Debug, Serialize)]
pub struct ReportCardStudentSummary {
    pub id: Uuid,
    pub student_code: Option<String>,
    pub first_names: String,
    pub last_names: String,
}

impl ReportCardStudentSummary {
    #[must_use]
    pub fn from_parts(student: &students::Model, person: &people::Model) -> Self {
        Self {
            id: student.id,
            student_code: student.student_code.clone(),
            first_names: person.first_names.clone(),
            last_names: person.last_names.clone(),
        }
    }
}

#[derive(Debug, Serialize)]
pub struct ReportCardCourseSummary {
    pub id: Uuid,
    pub section: String,
    pub school_year_id: Uuid,
    pub academic_level_id: Uuid,
    pub academic_level_name: String,
    pub stage: String,
    pub grading_regime: String,
}

impl ReportCardCourseSummary {
    #[must_use]
    pub fn from_parts(course: &courses::Model, level: &academic_levels::Model) -> Self {
        Self {
            id: course.id,
            section: course.section.clone(),
            school_year_id: course.school_year_id,
            academic_level_id: course.academic_level_id,
            academic_level_name: level.name.clone(),
            stage: stage_to_str(level.stage).to_string(),
            grading_regime: regime_to_str(level.grading_regime).to_string(),
        }
    }
}

/// Resultado de una materia en un lapso dentro del boletín.
#[derive(Debug, Serialize)]
pub struct ReportCardTermResult {
    pub term_id: Uuid,
    pub term_number: i16,
    pub qualitative_ebra: Option<String>,
    pub descriptive_summary: Option<String>,
}

/// Fila del boletín: una materia con sus 3 lapsos y su resultado anual.
#[derive(Debug, Serialize)]
pub struct ReportCardSubject {
    pub course_subject_id: Uuid,
    pub subject_id: Uuid,
    pub subject_name: String,
    pub report_card_order: Option<i32>,
    pub term_results: Vec<ReportCardTermResult>,
    pub annual_result: Option<AnnualResultSummary>,
}

#[derive(Debug, Serialize)]
pub struct ReportCardResponse {
    pub enrollment_id: Uuid,
    pub student: ReportCardStudentSummary,
    pub course: ReportCardCourseSummary,
    pub terms: Vec<TermEvaluationSummary>,
    pub subjects: Vec<ReportCardSubject>,
    /// Literal integral del grado (`A`–`E`), solo Primaria.
    pub integral_letter: Option<String>,
    pub via_homeroom_view: bool,
}

#[must_use]
pub fn term_result_summary(
    term: &crate::models::academic_terms::Model,
    result: &crate::models::term_subject_results::Model,
) -> ReportCardTermResult {
    ReportCardTermResult {
        term_id: term.id,
        term_number: term.term_number,
        qualitative_ebra: result
            .qualitative_ebra
            .map(qualitative_ebra_to_str)
            .map(str::to_string),
        descriptive_summary: result.descriptive_summary.clone(),
    }
}
