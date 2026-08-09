use chrono::NaiveDate;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::core::pagination::PaginationParams;

// ── School years ──────────────────────────────────────────────────────

#[derive(Debug, Deserialize)]
pub struct CreateSchoolYearRequest {
    /// Año natural de inicio del año escolar (p. ej. `2025`). El servicio
    /// genera `name = "{year_start}-{year_start+1}"` y `code = "SY{year_start}"`.
    pub year_start: i32,
    /// Fecha de inicio. Por defecto, 1 de septiembre del año de inicio.
    pub start_date: Option<NaiveDate>,
    /// Fecha de cierre. Por defecto, 31 de julio del año siguiente.
    pub end_date: Option<NaiveDate>,
    /// Forzar el flag `is_current`. Si es `None`, el servicio decide:
    /// `true` cuando hoy cae dentro del rango, `false` en caso contrario.
    pub override_is_current: Option<bool>,
}

#[derive(Debug, Default, Deserialize)]
pub struct UpdateSchoolYearRequest {
    pub start_date: Option<NaiveDate>,
    pub end_date: Option<NaiveDate>,
    /// Forzar manualmente el flag `is_current`. Cuando es `Some(_)`, el
    /// servicio desmarca el año vigente previo en la misma transacción.
    pub is_current: Option<bool>,
    pub is_archived: Option<bool>,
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
    /// Número de lapso (1, 2 o 3). El sistema educativo venezolano siempre
    /// trabaja con tres lapsos por año escolar.
    pub term_number: i16,
    pub name: Option<String>,
    pub start_date: NaiveDate,
    pub end_date: NaiveDate,
    #[serde(default)]
    pub is_open: bool,
    #[serde(default)]
    pub force_open: bool,
    #[serde(default)]
    pub is_default: bool,
}

#[derive(Debug, Default, Deserialize)]
pub struct UpdateAcademicTermRequest {
    pub name: Option<String>,
    pub start_date: Option<NaiveDate>,
    pub end_date: Option<NaiveDate>,
    pub is_open: Option<bool>,
    pub force_open: Option<bool>,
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
    pub is_default: bool,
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
    pub stage_order: i16,
    pub is_active: bool,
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
