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
    /// `"quantitative_0_20"` o `"qualitative_letters"`. Si se omite, se usa
    /// `quantitative_0_20`.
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
