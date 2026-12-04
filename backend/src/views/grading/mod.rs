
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


#[must_use]
pub fn evaluation_status_to_str(status: EvaluationStatus) -> &'static str {
    match status {
        EvaluationStatus::Draft => "draft",
        EvaluationStatus::Published => "published",
        EvaluationStatus::Closed => "closed",
        EvaluationStatus::Cancelled => "cancelled",
    }
}

#[must_use]
pub fn qualitative_ebra_to_str(letter: QualitativeEbra) -> &'static str {
    match letter {
        QualitativeEbra::E => "E",
        QualitativeEbra::B => "B",
        QualitativeEbra::R => "R",
        QualitativeEbra::A => "A",
    }
}

#[must_use]
pub fn descriptive_progress_to_str(progress: DescriptiveProgressType) -> &'static str {
    match progress {
        DescriptiveProgressType::Initiated => "initiated",
        DescriptiveProgressType::InProgress => "in_progress",
        DescriptiveProgressType::Consolidated => "consolidated",
    }
}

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

#[must_use]
pub fn annual_status_to_str(status: AnnualResultStatus) -> &'static str {
    match status {
        AnnualResultStatus::InProgress => "in_progress",
        AnnualResultStatus::Promoted => "promoted",
        AnnualResultStatus::Passed => "passed",
        AnnualResultStatus::Failed => "failed",
        AnnualResultStatus::InRemediation => "in_remediation",
        AnnualResultStatus::PassedRemediation => "passed_remediation",
    }
}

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

#[must_use]
pub fn decimal_string(value: Decimal) -> String {
    format!("{value:.2}")
}


#[derive(Debug, Clone, Serialize)]
pub struct TermEvaluationSummary {
    pub id: uuid::Uuid,
    pub term_number: i16,
    pub name: Option<String>,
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

#[derive(Serialize)]
pub struct GradingPage<T> {
    #[serde(flatten)]
    pub page: Page<T>,
    pub via_homeroom_view: bool,
}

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
