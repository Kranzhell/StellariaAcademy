//! Contratos de calificaciones.
//!
//! La validación de forma vive aquí; el ciclo de vida, el tope de pesos, la
//! ventana temporal y el régimen de calificación viven en `services/grading/`.
//! Los decimales viajan como texto con 2 decimales (`"14.25"`), que es la
//! precisión de `NUMERIC(4,2)` y lo que consume el frontend.

pub mod annual;
pub mod audit_summary;
pub mod evaluations;
pub mod gradebook;
pub mod grades;
pub mod report_card;
pub mod scope;
pub mod term_results;

pub use annual::*;
pub use audit_summary::*;
pub use evaluations::*;
pub use gradebook::*;
pub use grades::*;
pub use report_card::*;
pub use scope::*;
pub use term_results::*;

use sea_orm::entity::prelude::Decimal;
use serde::Serialize;

use crate::models::_entities::{
    academic_terms,
    sea_orm_active_enums::{
        AnnualResultStatus, DescriptiveProgressType, EvaluationStatus, QualitativeEbra,
        QualitativeFinalLetter,
    },
};
use crate::views::common::Page;
use crate::views::enrollments::EnrollmentCourseSummary;

// =============================================================================
// Traducciones enum ↔ contrato
// =============================================================================

/// Traduce el estado de evaluación al vocabulario de la API.
#[must_use]
pub fn evaluation_status_to_str(status: EvaluationStatus) -> &'static str {
    match status {
        EvaluationStatus::Draft => "draft",
        EvaluationStatus::Published => "published",
        EvaluationStatus::Closed => "closed",
        EvaluationStatus::Cancelled => "cancelled",
    }
}

/// Traduce una letra EBRA al vocabulario de la API.
#[must_use]
pub fn qualitative_ebra_to_str(letter: QualitativeEbra) -> &'static str {
    match letter {
        QualitativeEbra::E => "E",
        QualitativeEbra::B => "B",
        QualitativeEbra::R => "R",
        QualitativeEbra::A => "A",
    }
}

/// Traduce el progreso descriptivo al vocabulario de la API.
#[must_use]
pub fn descriptive_progress_to_str(progress: DescriptiveProgressType) -> &'static str {
    match progress {
        DescriptiveProgressType::Initiated => "initiated",
        DescriptiveProgressType::InProgress => "in_progress",
        DescriptiveProgressType::Consolidated => "consolidated",
    }
}

/// Parsea el estado de evaluación recibido por la API.
///
/// # Errors
///
/// Mensaje listo para `400 validation_error`.
pub fn parse_evaluation_status(raw: &str) -> Result<EvaluationStatus, String> {
    match raw {
        "draft" => Ok(EvaluationStatus::Draft),
        "published" => Ok(EvaluationStatus::Published),
        "closed" => Ok(EvaluationStatus::Closed),
        "cancelled" => Ok(EvaluationStatus::Cancelled),
        other => Err(format!(
            "invalid status '{other}' (expected draft, published, closed or cancelled)"
        )),
    }
}

/// Parsea una letra EBRA (`E`, `B`, `R`, `A`).
///
/// # Errors
///
/// Mensaje listo para `400 validation_error`.
pub fn parse_qualitative_ebra(raw: &str) -> Result<QualitativeEbra, String> {
    match raw {
        "E" => Ok(QualitativeEbra::E),
        "B" => Ok(QualitativeEbra::B),
        "R" => Ok(QualitativeEbra::R),
        "A" => Ok(QualitativeEbra::A),
        other => Err(format!(
            "invalid qualitative_ebra '{other}' (expected E, B, R or A)"
        )),
    }
}

/// Parsea el progreso descriptivo de Preescolar.
///
/// # Errors
///
/// Mensaje listo para `400 validation_error`.
pub fn parse_descriptive_progress(raw: &str) -> Result<DescriptiveProgressType, String> {
    match raw {
        "initiated" => Ok(DescriptiveProgressType::Initiated),
        "in_progress" => Ok(DescriptiveProgressType::InProgress),
        "consolidated" => Ok(DescriptiveProgressType::Consolidated),
        other => Err(format!(
            "invalid descriptive_progress '{other}' (expected initiated, in_progress or consolidated)"
        )),
    }
}

/// Traduce el estado del resultado anual al vocabulario de la API.
#[must_use]
pub fn annual_status_to_str(status: AnnualResultStatus) -> &'static str {
    match status {
        AnnualResultStatus::InProgress => "in_progress",
        AnnualResultStatus::Promoted => "promoted",
        AnnualResultStatus::Passed => "passed",
        AnnualResultStatus::Failed => "failed",
        // Variantes legacy del ENUM de BD: no se producen desde ADR-0021.
        AnnualResultStatus::InRemediation => "in_remediation",
        AnnualResultStatus::PassedRemediation => "passed_remediation",
    }
}

/// Traduce el literal final `A`–`E` de Primaria al vocabulario de la API.
#[must_use]
pub fn final_letter_to_str(letter: QualitativeFinalLetter) -> &'static str {
    match letter {
        QualitativeFinalLetter::A => "A",
        QualitativeFinalLetter::B => "B",
        QualitativeFinalLetter::C => "C",
        QualitativeFinalLetter::D => "D",
        QualitativeFinalLetter::E => "E",
    }
}

/// Formatea un decimal con la precisión de la base (`NUMERIC` 2 decimales).
#[must_use]
pub fn decimal_string(value: Decimal) -> String {
    format!("{value:.2}")
}

// =============================================================================
// Tipos compartidos
// =============================================================================

/// Resumen de lapso compartido por evaluaciones y resultados.
#[derive(Debug, Clone, Serialize)]
pub struct TermEvaluationSummary {
    pub id: uuid::Uuid,
    pub term_number: i16,
    pub name: Option<String>,
    /// Estado del lapso para que la planilla distinga edición de solo lectura.
    pub is_open: bool,
    pub force_open: bool,
}

impl From<&academic_terms::Model> for TermEvaluationSummary {
    fn from(model: &academic_terms::Model) -> Self {
        Self {
            id: model.id,
            term_number: model.term_number,
            name: model.name.clone(),
            is_open: model.is_open,
            force_open: model.force_open,
        }
    }
}

/// Página de grading con la marca de acceso `via_homeroom_view`.
#[derive(Serialize)]
pub struct GradingPage<T> {
    #[serde(flatten)]
    pub page: Page<T>,
    pub via_homeroom_view: bool,
}

/// Contexto legible constante de una materia de curso: nombre de la materia,
/// régimen de calificación de la etapa y curso (nivel + sección + año).
///
/// Las respuestas de notas y de resultados lo embeben de forma aditiva para que
/// la UI nunca tenga que resolver UUIDs por su cuenta.
#[derive(Debug, Clone, Default)]
pub struct GradingContextIdentity {
    pub subject_name: Option<String>,
    pub grading_regime: Option<String>,
    pub course: Option<EnrollmentCourseSummary>,
}

impl GradingContextIdentity {
    #[must_use]
    pub fn new(
        subject_name: Option<String>,
        grading_regime: Option<String>,
        course: Option<EnrollmentCourseSummary>,
    ) -> Self {
        Self {
            subject_name,
            grading_regime,
            course,
        }
    }
}
