
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::core::dto::grading::{
    EvaluationResponse, GradeResponse, TermEvaluationSummary, TermResultResponse,
};

#[derive(Debug, Serialize)]
pub struct GradebookCourseSubject {
    pub id: Uuid,
    pub course_id: Uuid,
    pub subject_id: Uuid,
    pub course_section: String,
    pub subject_name: String,
    pub course_stage: String,
    pub grading_regime: String,
}

#[derive(Debug, Serialize)]
pub struct GradebookEnrollment {
    pub id: Uuid,
    pub student_id: Uuid,
    pub student_code: Option<String>,
    pub first_names: Option<String>,
    pub last_names: Option<String>,
    pub status: String,
}

#[derive(Debug, Serialize)]
pub struct GradebookResponse {
    pub course_subject: GradebookCourseSubject,
    pub term: TermEvaluationSummary,
    pub evaluations: Vec<EvaluationResponse>,
    pub draft_evaluations: Vec<EvaluationResponse>,
    pub enrollments: Vec<GradebookEnrollment>,
    pub grades: Vec<GradeResponse>,
    pub term_results: Vec<TermResultResponse>,
    pub via_homeroom_view: bool,
    pub can_write: bool,
    pub school_year_status: String,
}

#[derive(Debug, Deserialize)]
pub struct GradebookQuery {
    pub course_subject_id: Uuid,
    pub term_id: Uuid,
}
