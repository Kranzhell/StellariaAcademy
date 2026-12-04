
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

use crate::models::_entities::sea_orm_active_enums::{
    AnnualResultStatus, DescriptiveProgressType, QualitativeEbra,
};
use crate::core::dto::enrollments::EnrollmentCourseSummary;

pub use crate::core::grading::{
    evaluation_status_to_str, parse_evaluation_status, GradingPage, TermEvaluationSummary,
};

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

pub use crate::core::ebra::final_letter_to_str;

#[must_use]
pub fn decimal_string(value: Decimal) -> String {
    format!("{value:.2}")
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
