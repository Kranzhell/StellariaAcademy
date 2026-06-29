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

// ── Courses ────────────────────────────────────────────────────────────

#[derive(Debug, Deserialize)]
pub struct CreateCourseRequest {
    pub school_year_id: Uuid,
    pub academic_level_id: Uuid,
    pub section: String,
    pub homeroom_teacher_id: Option<Uuid>,
    #[serde(default = "default_capacity")]
    pub max_capacity: i32,
}

fn default_capacity() -> i32 {
    30
}

#[derive(Debug, Serialize)]
pub struct CourseResponse {
    pub id: Uuid,
    pub school_year_id: Uuid,
    pub academic_level_id: Uuid,
    pub section: String,
    pub homeroom_teacher_id: Option<Uuid>,
    pub max_capacity: i32,
    pub created_at: DateTimeWithTimeZone,
    pub updated_at: DateTimeWithTimeZone,
    pub school_year: Option<SchoolYearSummary>,
    pub academic_level: Option<AcademicLevelSummary>,
}

#[derive(Debug, Serialize)]
pub struct SchoolYearSummary {
    pub id: Uuid,
    pub code: String,
    pub name: String,
}

#[derive(Debug, Serialize)]
pub struct AcademicLevelSummary {
    pub id: Uuid,
    pub level_number: i16,
    pub name: String,
}

#[derive(Debug, Default, Deserialize)]
pub struct ListCoursesQuery {
    #[serde(flatten)]
    pub pagination: PaginationParams,
    pub school_year_id: Option<Uuid>,
    pub academic_level_id: Option<Uuid>,
}
