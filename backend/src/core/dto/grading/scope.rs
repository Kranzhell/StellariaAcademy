
use serde::Serialize;
use uuid::Uuid;

use crate::core::dto::grading::TermEvaluationSummary;

#[derive(Debug, Serialize)]
pub struct MyScopeCourseSubject {
    pub id: Uuid,
    pub course_id: Uuid,
    pub course_section: String,
    pub level_name: Option<String>,
    pub subject_id: Uuid,
    pub subject_name: String,
    pub course_stage: String,
    pub grading_regime: String,
    pub can_write: bool,
    pub school_year_status: String,
    pub available_terms: Vec<TermEvaluationSummary>,
}

#[derive(Debug, Serialize)]
pub struct MyScopeResponse {
    pub stages: Vec<String>,
    pub course_subjects: Vec<MyScopeCourseSubject>,
    pub is_homeroom: bool,
}
