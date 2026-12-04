
use std::collections::{HashMap, HashSet};

use loco_rs::prelude::*;
use sea_orm::{
    ActiveModelTrait, ActiveValue, ColumnTrait, ConnectionTrait, EntityTrait, QueryFilter,
    QuerySelect, entity::prelude::DateTimeWithTimeZone,
};
use uuid::Uuid;

use crate::{
    core::Page,
    core::trimmed_opt,
    errors,
    models::{
        _entities::sea_orm_active_enums::{EvaluationStatus, TeacherAssignmentStatus},
        academic_terms, course_subjects,
        evaluations::{ActiveModel, EvaluationFilters, Model},
        student_evaluation_grades, teacher_assignments,
    },
    services::{
        enrollments::ensure_year_open,
        grading::{
            access::GradingAccess, begin_txn, ensure_grading_window, load_course_subject_context,
        },
    },
    core::grading::{
        GradingPage, TermEvaluationSummary, evaluation_status_to_str, parse_evaluation_status,
    },
};

use chrono::NaiveDate;
use loco_rs::model::query::PaginationQuery;
use serde::{Deserialize, Serialize};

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
        model: &Model,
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

pub async fn create(
    ctx: &AppContext,
    course_subject_id: Uuid,
    req: &CreateEvaluationRequest,
    access: &GradingAccess,
) -> Result<EvaluationResponse> {
    let context = load_course_subject_context(&ctx.db, course_subject_id).await?;
    access.ensure_write(&context.course_subject)?;
    ensure_year_open(&ctx.db, context.course.school_year_id).await?;
    ensure_grading_window(&ctx.db, context.course.school_year_id, req.term_id).await?;
    if let Some(assignment_id) = req.teacher_assignment_id {
        ensure_assignment_active(&ctx.db, assignment_id, course_subject_id).await?;
    }

    let now: DateTimeWithTimeZone = chrono::Utc::now().into();
    let txn = begin_txn(ctx).await?;
    ensure_year_open(&txn, context.course.school_year_id).await?;
    ensure_grading_window(&txn, context.course.school_year_id, req.term_id).await?;
    lock_course_subject(&txn, course_subject_id).await?;
    let evaluation_number = Model::next_number(&txn, course_subject_id, req.term_id).await?;
    let (status, published_at) = if req.auto_publish {
        (EvaluationStatus::Published, Some(now))
    } else {
        (EvaluationStatus::Draft, None)
    };
    let model = ActiveModel {
        id: ActiveValue::Set(Uuid::new_v4()),
        course_subject_id: ActiveValue::Set(course_subject_id),
        term_id: ActiveValue::Set(req.term_id),
        teacher_assignment_id: ActiveValue::Set(req.teacher_assignment_id),
        evaluation_number: ActiveValue::Set(evaluation_number),
        title: ActiveValue::Set(req.title.trim().to_string()),
        description: ActiveValue::Set(trimmed_opt(&req.description)),
        status: ActiveValue::Set(status),
        weight_percentage: ActiveValue::Set(None),
        due_on: ActiveValue::Set(req.due_on),
        created_by_employee_id: ActiveValue::Set(access.actor_employee_id()),
        published_at: ActiveValue::Set(published_at),
        closed_at: ActiveValue::Set(None),
        created_at: ActiveValue::Set(now),
        updated_at: ActiveValue::Set(now),
        deleted_at: ActiveValue::Set(None),
    }
    .insert(&txn)
    .await?;
    txn.commit().await?;
    response(&ctx.db, &model).await
}

pub async fn list(
    ctx: &AppContext,
    course_subject_id: Uuid,
    query: &ListEvaluationsQuery,
    access: &GradingAccess,
) -> Result<GradingPage<EvaluationResponse>> {
    let context = load_course_subject_context(&ctx.db, course_subject_id).await?;
    access.ensure_read(&context.course_subject)?;
    let status = query.status_enum().map_err(errors::validation_error)?;
    let filters = EvaluationFilters {
        term_id: query.term_id,
        status,
    };
    let page = Model::paginate_active_for_course_subject(
        &ctx.db,
        course_subject_id,
        &query.pagination,
        &filters,
    )
    .await?;
    let relations = Relations::load(&ctx.db, &page.page).await?;
    let via_homeroom_view = access.via_homeroom_view(&context.course_subject);
    Ok(GradingPage {
        page: Page::map(page, |model| relations.response(&model)),
        via_homeroom_view,
    })
}

pub async fn get(ctx: &AppContext, id: Uuid, access: &GradingAccess) -> Result<EvaluationResponse> {
    let model = Model::find_active_by_id(&ctx.db, id).await?;
    let context = load_course_subject_context(&ctx.db, model.course_subject_id).await?;
    access.ensure_read(&context.course_subject)?;
    response(&ctx.db, &model).await
}

pub async fn update(
    ctx: &AppContext,
    id: Uuid,
    req: &UpdateEvaluationRequest,
    access: &GradingAccess,
) -> Result<EvaluationResponse> {
    let model = Model::find_active_by_id(&ctx.db, id).await?;
    let context = load_course_subject_context(&ctx.db, model.course_subject_id).await?;
    access.ensure_write(&context.course_subject)?;
    ensure_year_open(&ctx.db, context.course.school_year_id).await?;
    ensure_grading_window(&ctx.db, context.course.school_year_id, model.term_id).await?;

    let now: DateTimeWithTimeZone = chrono::Utc::now().into();
    if let Some(raw_status) = req.status.as_deref() {
        let target = parse_evaluation_status(raw_status).map_err(errors::validation_error)?;
        return transition(ctx, model, target, now).await;
    }

    if !matches!(
        model.status,
        EvaluationStatus::Draft | EvaluationStatus::Published
    ) {
        return Err(errors::business_conflict(
            "evaluation_status_invalid",
            "Only draft or published evaluations can be edited",
        ));
    }
    if let Some(assignment_id) = req.teacher_assignment_id.flatten() {
        ensure_assignment_active(&ctx.db, assignment_id, model.course_subject_id).await?;
    }

    let txn = begin_txn(ctx).await?;
    ensure_year_open(&txn, context.course.school_year_id).await?;
    ensure_grading_window(&txn, context.course.school_year_id, model.term_id).await?;
    lock_course_subject(&txn, model.course_subject_id).await?;
    let mut active: ActiveModel = model.into();
    if let Some(title) = req.title.as_deref() {
        active.title = ActiveValue::Set(title.trim().to_string());
    }
    if let Some(description) = req.description.as_ref() {
        active.description = ActiveValue::Set(trimmed_opt(description));
    }
    if let Some(due_on) = req.due_on.as_ref() {
        active.due_on = ActiveValue::Set(*due_on);
    }
    if let Some(assignment_id) = req.teacher_assignment_id.as_ref() {
        active.teacher_assignment_id = ActiveValue::Set(*assignment_id);
    }
    active.updated_at = ActiveValue::Set(now);
    let updated = active.update(&txn).await?;
    txn.commit().await?;
    response(&ctx.db, &updated).await
}

pub async fn delete(ctx: &AppContext, id: Uuid, access: &GradingAccess) -> Result<()> {
    let model = Model::find_active_by_id(&ctx.db, id).await?;
    let context = load_course_subject_context(&ctx.db, model.course_subject_id).await?;
    access.ensure_write(&context.course_subject)?;
    ensure_year_open(&ctx.db, context.course.school_year_id).await?;
    ensure_grading_window(&ctx.db, context.course.school_year_id, model.term_id).await?;
    if !matches!(
        model.status,
        EvaluationStatus::Draft | EvaluationStatus::Published
    ) {
        return Err(errors::business_conflict(
            "evaluation_status_invalid",
            "Only draft or published evaluations can be deleted",
        ));
    }
    let has_grades = student_evaluation_grades::Entity::find()
        .filter(student_evaluation_grades::Column::EvaluationId.eq(model.id))
        .count(&ctx.db)
        .await?
        > 0;
    if has_grades {
        return Err(errors::evaluation_has_grades());
    }
    let mut active: ActiveModel = model.into();
    let now: DateTimeWithTimeZone = chrono::Utc::now().into();
    active.deleted_at = ActiveValue::Set(Some(now));
    active.updated_at = ActiveValue::Set(now);
    active.update(&ctx.db).await?;
    Ok(())
}

async fn transition(
    ctx: &AppContext,
    model: Model,
    target: EvaluationStatus,
    now: DateTimeWithTimeZone,
) -> Result<EvaluationResponse> {
    let (status, published_at, closed_at) = match (model.status, target) {
        (EvaluationStatus::Draft, EvaluationStatus::Published) => {
            (EvaluationStatus::Published, Some(now), None)
        }
        (EvaluationStatus::Draft, EvaluationStatus::Cancelled) => {
            (EvaluationStatus::Cancelled, None, Some(now))
        }
        (EvaluationStatus::Published, EvaluationStatus::Closed) => {
            (EvaluationStatus::Closed, None, Some(now))
        }
        (EvaluationStatus::Published, EvaluationStatus::Cancelled) => {
            (EvaluationStatus::Cancelled, None, Some(now))
        }
        _ => {
            return Err(errors::business_conflict(
                "evaluation_status_invalid",
                format!(
                    "Invalid evaluation transition from '{}' to '{}'",
                    evaluation_status_to_str(model.status),
                    evaluation_status_to_str(target)
                ),
            ));
        }
    };
    let mut active: ActiveModel = model.into();
    active.status = ActiveValue::Set(status);
    if let Some(published_at) = published_at {
        active.published_at = ActiveValue::Set(Some(published_at));
    }
    if let Some(closed_at) = closed_at {
        active.closed_at = ActiveValue::Set(Some(closed_at));
    }
    active.updated_at = ActiveValue::Set(now);
    let updated = active.update(&ctx.db).await?;
    response(&ctx.db, &updated).await
}

async fn lock_course_subject(db: &impl ConnectionTrait, course_subject_id: Uuid) -> Result<()> {
    course_subjects::Entity::find_by_id(course_subject_id)
        .lock_exclusive()
        .one(db)
        .await?;
    Ok(())
}

async fn ensure_assignment_active(
    db: &impl ConnectionTrait,
    assignment_id: Uuid,
    course_subject_id: Uuid,
) -> Result<()> {
    let assignment = teacher_assignments::Model::find_live_by_id(db, assignment_id).await?;
    if assignment.course_subject_id != course_subject_id {
        return Err(errors::validation_error(
            "teacher_assignment does not belong to the course subject",
        ));
    }
    if assignment.status != TeacherAssignmentStatus::Active {
        return Err(errors::business_conflict(
            "teacher_assignment_not_active",
            "The teacher assignment is not active",
        ));
    }
    Ok(())
}

async fn response(db: &impl ConnectionTrait, model: &Model) -> Result<EvaluationResponse> {
    let course_subject = course_subjects::Entity::find_by_id(model.course_subject_id)
        .one(db)
        .await?;
    let term = academic_terms::Entity::find_by_id(model.term_id)
        .one(db)
        .await?;
    Ok(EvaluationResponse::from_parts(
        model,
        course_subject.as_ref(),
        term.as_ref(),
    ))
}

#[derive(Default)]
struct Relations {
    course_subjects: HashMap<Uuid, course_subjects::Model>,
    terms: HashMap<Uuid, academic_terms::Model>,
}

impl Relations {
    async fn load(db: &impl ConnectionTrait, models: &[Model]) -> Result<Self> {
        let course_subject_ids = unique_ids(models.iter().map(|model| model.course_subject_id));
        let term_ids = unique_ids(models.iter().map(|model| model.term_id));
        let mut relations = Self::default();
        if !course_subject_ids.is_empty() {
            let rows = course_subjects::Entity::find()
                .filter(course_subjects::Column::Id.is_in(course_subject_ids))
                .all(db)
                .await?;
            relations.course_subjects = rows.into_iter().map(|row| (row.id, row)).collect();
        }
        if !term_ids.is_empty() {
            let rows = academic_terms::Entity::find()
                .filter(academic_terms::Column::Id.is_in(term_ids))
                .all(db)
                .await?;
            relations.terms = rows.into_iter().map(|row| (row.id, row)).collect();
        }
        Ok(relations)
    }

    fn response(&self, model: &Model) -> EvaluationResponse {
        EvaluationResponse::from_parts(
            model,
            self.course_subjects.get(&model.course_subject_id),
            self.terms.get(&model.term_id),
        )
    }
}

fn unique_ids(iter: impl Iterator<Item = Uuid>) -> Vec<Uuid> {
    iter.collect::<HashSet<_>>().into_iter().collect()
}
