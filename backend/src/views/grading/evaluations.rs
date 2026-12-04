
use chrono::NaiveDate;
use loco_rs::model::query::PaginationQuery;
use sea_orm::entity::prelude::DateTimeWithTimeZone;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::models::_entities::{
    academic_terms, course_subjects, sea_orm_active_enums::EvaluationStatus,
};
use crate::models::evaluations;
use crate::views::grading::{
    TermEvaluationSummary, evaluation_status_to_str, parse_evaluation_status,
};

#[derive(Debug, Deserialize)]
pub struct CreateEvaluationRequest {
    pub term_id: Uuid,
    pub teacher_assignment_id: Option<Uuid>,
    pub title: String,
    pub description: Option<String>,
    pub due_on: Option<NaiveDate>,
    #[serde(default)]
    pub auto_publish: bool,
}

impl CreateEvaluationRequest {
    pub fn validate(&self) -> Result<(), String> {
        validate_title(&self.title)?;
        validate_description(self.description.as_deref())
    }
}

#[derive(Debug, Default, Deserialize)]
pub struct UpdateEvaluationRequest {
    pub title: Option<String>,
    #[serde(default, deserialize_with = "deserialize_optional_string")]
    pub description: Option<Option<String>>,
    #[serde(default, deserialize_with = "deserialize_optional_date")]
    pub due_on: Option<Option<NaiveDate>>,
    #[serde(default, deserialize_with = "deserialize_optional_uuid")]
    pub teacher_assignment_id: Option<Option<Uuid>>,
    pub status: Option<String>,
}

impl UpdateEvaluationRequest {
    pub fn validate(&self) -> Result<(), String> {
        let has_field = self.title.is_some()
            || self.description.is_some()
            || self.due_on.is_some()
            || self.teacher_assignment_id.is_some();
        if !has_field && self.status.is_none() {
            return Err("at least one field must be provided".to_string());
        }
        if self.status.is_some() && has_field {
            return Err("status cannot be changed together with other fields".to_string());
        }
        if let Some(title) = self.title.as_deref() {
            validate_title(title)?;
        }
        if let Some(Some(description)) = self.description.as_ref() {
            validate_description(Some(description))?;
        }
        if let Some(status) = self.status.as_deref() {
            parse_evaluation_status(status)?;
        }
        Ok(())
    }
}

#[derive(Debug, Deserialize)]
pub struct ListEvaluationsQuery {
    pub term_id: Option<Uuid>,
    pub status: Option<String>,
    #[serde(flatten)]
    pub pagination: PaginationQuery,
}

impl ListEvaluationsQuery {
    pub fn status_enum(&self) -> Result<Option<EvaluationStatus>, String> {
        self.status
            .as_deref()
            .map(parse_evaluation_status)
            .transpose()
    }
}

#[derive(Debug, Serialize)]
pub struct CourseSubjectEvaluationSummary {
    pub id: Uuid,
    pub course_id: Uuid,
    pub subject_id: Uuid,
}

impl From<&course_subjects::Model> for CourseSubjectEvaluationSummary {
    fn from(model: &course_subjects::Model) -> Self {
        Self {
            id: model.id,
            course_id: model.course_id,
            subject_id: model.subject_id,
        }
    }
}

#[derive(Debug, Serialize)]
pub struct EvaluationResponse {
    pub id: Uuid,
    pub course_subject_id: Uuid,
    pub term_id: Uuid,
    pub teacher_assignment_id: Option<Uuid>,
    pub evaluation_number: i32,
    pub title: String,
    pub description: Option<String>,
    pub status: String,
    pub due_on: Option<NaiveDate>,
    pub published_at: Option<DateTimeWithTimeZone>,
    pub closed_at: Option<DateTimeWithTimeZone>,
    pub created_at: DateTimeWithTimeZone,
    pub updated_at: DateTimeWithTimeZone,
    pub course_subject: Option<CourseSubjectEvaluationSummary>,
    pub term: Option<TermEvaluationSummary>,
}

impl EvaluationResponse {
    #[must_use]
    pub fn from_parts(
        model: &evaluations::Model,
        course_subject: Option<&course_subjects::Model>,
        term: Option<&academic_terms::Model>,
    ) -> Self {
        Self {
            id: model.id,
            course_subject_id: model.course_subject_id,
            term_id: model.term_id,
            teacher_assignment_id: model.teacher_assignment_id,
            evaluation_number: model.evaluation_number,
            title: model.title.clone(),
            description: model.description.clone(),
            status: evaluation_status_to_str(model.status).to_string(),
            due_on: model.due_on,
            published_at: model.published_at,
            closed_at: model.closed_at,
            created_at: model.created_at,
            updated_at: model.updated_at,
            course_subject: course_subject.map(CourseSubjectEvaluationSummary::from),
            term: term.map(TermEvaluationSummary::from),
        }
    }
}


fn validate_title(title: &str) -> Result<(), String> {
    let trimmed = title.trim();
    if trimmed.is_empty() || trimmed.chars().count() > 150 {
        return Err("title must be between 1 and 150 characters".to_string());
    }
    Ok(())
}

fn validate_description(description: Option<&str>) -> Result<(), String> {
    if let Some(description) = description
        && description.chars().count() > 2000
    {
        return Err("description must be at most 2000 characters".to_string());
    }
    Ok(())
}

fn deserialize_optional_uuid<'de, D>(deserializer: D) -> Result<Option<Option<Uuid>>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    Option::<Uuid>::deserialize(deserializer).map(Some)
}

fn deserialize_optional_string<'de, D>(deserializer: D) -> Result<Option<Option<String>>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    Option::<String>::deserialize(deserializer).map(Some)
}

fn deserialize_optional_date<'de, D>(deserializer: D) -> Result<Option<Option<NaiveDate>>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    Option::<NaiveDate>::deserialize(deserializer).map(Some)
}
