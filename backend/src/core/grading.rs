use serde::Serialize;

use crate::core::pagination::Page;
use crate::models::_entities::{academic_terms, sea_orm_active_enums::EvaluationStatus};

#[derive(Serialize)]
pub struct GradingPage<T> {
    #[serde(flatten)]
    pub page: Page<T>,
    pub via_homeroom_view: bool,
}

#[must_use]
pub fn evaluation_status_to_str(status: EvaluationStatus) -> &'static str {
    match status {
        EvaluationStatus::Draft => "draft",
        EvaluationStatus::Published => "published",
        EvaluationStatus::Closed => "closed",
        EvaluationStatus::Cancelled => "cancelled",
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
