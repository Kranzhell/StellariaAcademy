
use chrono::NaiveDate;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::models::_entities::{
    academic_levels, academic_terms, school_years,
    sea_orm_active_enums::{AcademicStage, GradingRegimeType, SchoolYearStatus},
};


#[must_use]
pub fn status_to_str(status: SchoolYearStatus) -> &'static str {
    match status {
        SchoolYearStatus::Planned => "planned",
        SchoolYearStatus::Active => "active",
        SchoolYearStatus::Closed => "closed",
    }
}

pub fn parse_status(raw: &str) -> Result<SchoolYearStatus, String> {
    match raw {
        "planned" => Ok(SchoolYearStatus::Planned),
        "active" => Ok(SchoolYearStatus::Active),
        "closed" => Ok(SchoolYearStatus::Closed),
        other => Err(format!(
            "invalid status '{other}' (expected planned, active or closed)"
        )),
    }
}

#[must_use]
pub fn stage_to_str(stage: AcademicStage) -> &'static str {
    match stage {
        AcademicStage::Preschool => "preschool",
        AcademicStage::Primary => "primary",
        AcademicStage::HighSchool => "high_school",
    }
}

#[must_use]
pub fn regime_to_str(regime: GradingRegimeType) -> &'static str {
    match regime {
        GradingRegimeType::Descriptive => "descriptive",
        GradingRegimeType::QualitativePrimary => "qualitative_primary",
        GradingRegimeType::Quantitative120 => "quantitative_1_20",
    }
}


#[derive(Debug, Deserialize)]
pub struct ListSchoolYearsQuery {
    pub status: Option<String>,
    #[serde(flatten)]
    pub pagination: loco_rs::model::query::PaginationQuery,
}

#[derive(Debug, Deserialize)]
pub struct CreateSchoolYearRequest {
    pub year_start: i32,
    pub start_date: Option<NaiveDate>,
    pub end_date: Option<NaiveDate>,
}

impl CreateSchoolYearRequest {
    pub fn validate(&self) -> Result<(), String> {
        if !(2010..=2100).contains(&self.year_start) {
            return Err("year_start must be between 2010 and 2100".to_string());
        }
        validate_date_range(self.start_date, self.end_date)
    }
}

#[derive(Debug, Deserialize)]
pub struct UpdateSchoolYearRequest {
    pub start_date: Option<NaiveDate>,
    pub end_date: Option<NaiveDate>,
    pub status: Option<String>,
}

impl UpdateSchoolYearRequest {
    pub fn validate(&self) -> Result<(), String> {
        validate_date_range(self.start_date, self.end_date)
    }
}

#[derive(Debug, Deserialize)]
pub struct UpdateTermRequest {
    pub start_date: Option<NaiveDate>,
    pub end_date: Option<NaiveDate>,
    pub is_open: Option<bool>,
    pub force_open: Option<bool>,
}

impl UpdateTermRequest {
    pub fn validate(&self) -> Result<(), String> {
        validate_date_range(self.start_date, self.end_date)
    }
}

#[derive(Debug, Deserialize)]
pub struct UpdateLevelRequest {
    pub is_active: bool,
}

fn validate_date_range(start: Option<NaiveDate>, end: Option<NaiveDate>) -> Result<(), String> {
    if let (Some(start), Some(end)) = (start, end)
        && end <= start
    {
        return Err("end_date must be greater than start_date".to_string());
    }
    Ok(())
}


#[derive(Debug, Serialize)]
pub struct SchoolYearResponse {
    pub id: Uuid,
    pub code: String,
    pub name: String,
    pub start_date: NaiveDate,
    pub end_date: NaiveDate,
    pub status: String,
    pub term_count: u8,
    pub open_terms: u8,
}

impl SchoolYearResponse {
    #[must_use]
    pub fn with_term_counts(model: &school_years::Model, term_count: u8, open_terms: u8) -> Self {
        Self {
            id: model.id,
            code: model.code.clone(),
            name: model.name.clone(),
            start_date: model.start_date,
            end_date: model.end_date,
            status: status_to_str(model.status).to_string(),
            term_count,
            open_terms,
        }
    }
}

impl From<&school_years::Model> for SchoolYearResponse {
    fn from(model: &school_years::Model) -> Self {
        Self::with_term_counts(model, 0, 0)
    }
}

impl From<school_years::Model> for SchoolYearResponse {
    fn from(model: school_years::Model) -> Self {
        Self::from(&model)
    }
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

impl From<&academic_terms::Model> for AcademicTermResponse {
    fn from(model: &academic_terms::Model) -> Self {
        Self {
            id: model.id,
            school_year_id: model.school_year_id,
            term_number: model.term_number,
            name: model.name.clone(),
            start_date: model.start_date,
            end_date: model.end_date,
            is_open: model.is_open,
            force_open: model.force_open,
        }
    }
}

#[derive(Debug, Serialize)]
pub struct CloseImpactResponse {
    pub draft_evaluations: u64,
    pub primary_subjects_to_consolidate: u64,
    pub enrollments_without_result: u64,
}

#[derive(Debug, Serialize)]
pub struct YearCloseUnresolvedEnrollment {
    pub enrollment_id: Uuid,
    pub student_name: String,
    pub reason: String,
}

#[derive(Debug, Serialize)]
pub struct YearCloseProjected {
    pub promoted: u64,
    pub repeating: u64,
    pub graduated: u64,
    pub unresolved: u64,
}

#[derive(Debug, Serialize)]
pub struct YearCloseImpactResponse {
    pub open_terms: u64,
    pub draft_evaluations: u64,
    pub primary_without_integral: u64,
    pub total_unresolved: u64,
    pub unresolved_enrollments: Vec<YearCloseUnresolvedEnrollment>,
    pub projected: YearCloseProjected,
}


fn default_copy_capacity() -> bool {
    true
}

#[derive(Debug, Clone, Deserialize)]
pub struct CloneStructureOptions {
    pub source_school_year_id: Uuid,
    #[serde(default)]
    pub copy_homeroom_team: bool,
    #[serde(default)]
    pub copy_specialists: bool,
    #[serde(default = "default_copy_capacity")]
    pub copy_capacity: bool,
}

impl CloneStructureOptions {
    pub fn validate(&self, target_id: Uuid) -> Result<(), String> {
        if self.source_school_year_id == target_id {
            return Err(
                "source_school_year_id must differ from the target school year".to_string(),
            );
        }
        Ok(())
    }
}

pub type CloneStructureRequest = CloneStructureOptions;

pub type CloneStructurePreviewQuery = CloneStructureOptions;

#[derive(Debug, Clone, Serialize)]
pub struct ClonePlannedCourse {
    pub source_course_id: Uuid,
    pub level_id: Uuid,
    pub level_name: String,
    pub section: String,
    pub subjects: usize,
}

#[derive(Debug, Clone, Serialize)]
pub struct CloneSkippedCourse {
    pub source_course_id: Uuid,
    pub level_id: Uuid,
    pub level_name: String,
    pub section: String,
    pub reason: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct CloneSkippedLevel {
    pub level_id: Uuid,
    pub level_name: String,
    pub courses: usize,
}

#[derive(Debug, Clone, Serialize)]
pub struct CloneSkippedTeacher {
    pub source_course_id: Uuid,
    pub employee_id: Uuid,
    pub role: String,
    pub name: String,
    pub reason: String,
}

#[derive(Debug, Serialize)]
pub struct CloneStructurePreviewResponse {
    pub source_school_year_id: Uuid,
    pub source_school_year_name: String,
    pub target_school_year_id: Uuid,
    pub target_school_year_name: String,
    pub planned_courses: Vec<ClonePlannedCourse>,
    pub planned_team_members: usize,
    pub planned_specialists: usize,
    pub skipped_existing_courses: Vec<CloneSkippedCourse>,
    pub skipped_inactive_levels: Vec<CloneSkippedLevel>,
    pub skipped_inactive_teachers: Vec<CloneSkippedTeacher>,
    pub skipped_conflicting_teachers: Vec<CloneSkippedTeacher>,
    pub skipped_existing_specialists: usize,
}

#[derive(Debug, Serialize)]
pub struct CloneStructureResponse {
    pub created_courses: usize,
    pub created_course_subjects: usize,
    pub created_team_members: usize,
    pub created_specialists: usize,
    pub renamed_existing_courses: usize,
    pub created_course_ids: Vec<Uuid>,
    pub skipped_existing_courses: Vec<CloneSkippedCourse>,
    pub skipped_inactive_levels: Vec<CloneSkippedLevel>,
    pub skipped_inactive_teachers: Vec<CloneSkippedTeacher>,
    pub skipped_conflicting_teachers: Vec<CloneSkippedTeacher>,
    pub skipped_existing_specialists: usize,
}


#[derive(Debug, Clone, Deserialize)]
pub struct PromoteYearOverride {
    pub enrollment_id: Uuid,
    pub target_course_id: Uuid,
}

#[derive(Debug, Clone, Deserialize)]
pub struct PromoteYearOptions {
    pub source_school_year_id: Uuid,
    #[serde(default)]
    pub auto_expand_capacity: bool,
    #[serde(default)]
    pub mapping_overrides: Vec<PromoteYearOverride>,
}

impl PromoteYearOptions {
    pub fn validate(&self, target_id: Uuid) -> Result<(), String> {
        if self.source_school_year_id == target_id {
            return Err(
                "source_school_year_id must differ from the target school year".to_string(),
            );
        }
        Ok(())
    }
}

pub type PromoteYearRequest = PromoteYearOptions;

pub type PromoteYearPreviewQuery = PromoteYearOptions;

#[derive(Debug, Serialize)]
pub struct PromoteYearProposal {
    pub enrollment_id: Uuid,
    pub student_id: Uuid,
    pub student_name: String,
    pub source_course_id: Uuid,
    pub source_status: String,
    pub target_course_id: Uuid,
    pub mapping: String,
}

#[derive(Debug, Serialize)]
pub struct PromoteYearOmission {
    pub enrollment_id: Uuid,
    pub student_name: String,
    pub status: String,
    pub reason: String,
}

#[derive(Debug, Serialize)]
pub struct PromoteYearCourseSummary {
    pub course_id: Uuid,
    pub planned_incoming: u64,
    pub current_active: u64,
    pub max_capacity: i32,
    pub free_slots: u64,
    pub capacity_deficit: u64,
    pub proposed_capacity: i32,
    pub can_auto_expand: bool,
}

#[derive(Debug, Serialize)]
pub struct PromoteYearPreviewResponse {
    pub source_school_year_id: Uuid,
    pub source_school_year_name: String,
    pub target_school_year_id: Uuid,
    pub target_school_year_name: String,
    pub planned: Vec<PromoteYearProposal>,
    pub skipped: Vec<PromoteYearOmission>,
    pub courses: Vec<PromoteYearCourseSummary>,
    pub planned_count: usize,
    pub skipped_unresolved: usize,
    pub capacity_conflicts: usize,
}

#[derive(Debug, Serialize)]
pub struct PromoteYearResponse {
    pub created: u64,
    pub skipped_ineligible: u64,
    pub skipped_already_enrolled: u64,
    pub skipped_unresolved: u64,
    pub expanded_courses: Vec<Uuid>,
    pub created_enrollment_ids: Vec<Uuid>,
    pub courses: Vec<PromoteYearCourseSummary>,
}

#[derive(Debug, Serialize)]
pub struct AcademicLevelResponse {
    pub id: Uuid,
    pub level_number: i16,
    pub name: String,
    pub stage: String,
    pub grading_regime: String,
    pub stage_order: i16,
    pub is_active: bool,
}

impl From<&academic_levels::Model> for AcademicLevelResponse {
    fn from(model: &academic_levels::Model) -> Self {
        Self {
            id: model.id,
            level_number: model.level_number,
            name: model.name.clone(),
            stage: stage_to_str(model.stage).to_string(),
            grading_regime: regime_to_str(model.grading_regime).to_string(),
            stage_order: model.stage_order,
            is_active: model.is_active,
        }
    }
}

impl From<academic_levels::Model> for AcademicLevelResponse {
    fn from(model: academic_levels::Model) -> Self {
        Self::from(&model)
    }
}
