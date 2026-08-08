use chrono::NaiveDate;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::core::pagination::PaginationParams;

// ── School years ──────────────────────────────────────────────────────

#[derive(Debug, Deserialize)]
pub struct CreateSchoolYearRequest {
    pub code: String,
    pub name: String,
    pub start_date: NaiveDate,
    pub end_date: NaiveDate,
    #[serde(default)]
    pub is_current: bool,
}

#[derive(Debug, Serialize)]
pub struct SchoolYearResponse {
    pub id: Uuid,
    pub code: String,
    pub name: String,
    pub start_date: NaiveDate,
    pub end_date: NaiveDate,
    pub is_current: bool,
    pub is_archived: bool,
}

// ── Academic terms ────────────────────────────────────────────────────

#[derive(Debug, Deserialize)]
pub struct CreateAcademicTermRequest {
    pub term_number: i16,
    pub name: Option<String>,
    pub start_date: NaiveDate,
    pub end_date: NaiveDate,
    #[serde(default)]
    pub is_open: bool,
    #[serde(default)]
    pub force_open: bool,
}

#[derive(Debug, Serialize)]
pub struct AcademicTermResponse {
    pub id: Uuid,
    pub school_year_id: Uuid,
    pub term_number: i16,
    pub name: Option<String>,
    pub start_date: NaiveDate,
    pub end_date: NaiveDate,
    pub is_open: bool,
    pub force_open: bool,
}

// ── Academic levels ───────────────────────────────────────────────────

#[derive(Debug, Deserialize)]
pub struct CreateAcademicLevelRequest {
    pub level_number: i16,
    pub name: String,
    pub stage: String,
    pub default_grading_scale: String,
}

#[derive(Debug, Serialize)]
pub struct AcademicLevelResponse {
    pub id: Uuid,
    pub level_number: i16,
    pub name: String,
    pub stage: String,
    pub default_grading_scale: String,
}

// ── Query params para paginación cursor-based ─────────────────────────────────

/// Query string para `GET /api/v1/school-years`. Embebe [`PaginationParams`].
#[derive(Debug, Default, Deserialize)]
pub struct ListSchoolYearsQuery {
    #[serde(flatten)]
    pub pagination: PaginationParams,
}

/// Query string para `GET /api/v1/school-years/{id}/terms`. Embebe
/// [`PaginationParams`].
#[derive(Debug, Default, Deserialize)]
pub struct ListAcademicTermsQuery {
    #[serde(flatten)]
    pub pagination: PaginationParams,
}

/// Query string para `GET /api/v1/academic-levels`. Embebe [`PaginationParams`].
#[derive(Debug, Default, Deserialize)]
pub struct ListAcademicLevelsQuery {
    #[serde(flatten)]
    pub pagination: PaginationParams,
}
