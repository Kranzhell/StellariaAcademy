use chrono::Utc;
use sea_orm::Set;
use uuid::Uuid;

use crate::core::errors::{AppError, constraint_name, is_unique_violation};
use crate::core::pagination::{Page, build_page};
use crate::core::state::AppState;
use crate::entities::sea_orm_active_enums::GradingScaleType;
use crate::entities::subjects;
use crate::modules::enrollments::dto::*;
use crate::modules::enrollments::repositories;

// ── Subjects ───────────────────────────────────────────────────────────

pub async fn create_subject(
    state: &AppState,
    req: CreateSubjectRequest,
) -> Result<SubjectResponse, AppError> {
    validate_subject_request(&req)?;
    let grading_scale = parse_grading_scale(req.default_grading_scale.as_deref())?;

    let now: sea_orm::entity::prelude::DateTimeWithTimeZone = Utc::now().into();

    let model = subjects::ActiveModel {
        id: Set(Uuid::new_v4()),
        code: Set(req.code.clone()),
        name: Set(req.name.clone()),
        is_specialty: Set(req.is_specialty),
        report_card_order: Set(req.report_card_order),
        default_grading_scale: Set(grading_scale),
        created_at: Set(now),
        updated_at: Set(now),
        deleted_at: Set(None),
    };

    let inserted = repositories::insert_subject(&state.db, model)
        .await
        .map_err(translate_subject_db_err)?;

    Ok(to_subject_response(&inserted))
}

pub async fn list_subjects(
    state: &AppState,
    query: ListSubjectsQuery,
) -> Result<Page<SubjectResponse>, AppError> {
    let limit = query.pagination.effective_limit();
    let fetch_limit = (limit as u64).saturating_add(1);

    let cursor = match query.pagination.cursor.as_deref() {
        Some(c) => Some(crate::core::pagination::decode_cursor(c)?),
        None => None,
    };

    let rows =
        repositories::list_subjects_paginated(&state.db, cursor, fetch_limit, query.is_specialty)
            .await?;

    Ok(build_page(
        rows.into_iter().map(|m| to_subject_response(&m)).collect(),
        limit,
        |r| (r.created_at.into(), r.id),
    ))
}

pub async fn get_subject(state: &AppState, id: Uuid) -> Result<SubjectResponse, AppError> {
    let subject = repositories::find_subject_by_id(&state.db, id)
        .await?
        .ok_or(AppError::NotFound)?;
    Ok(to_subject_response(&subject))
}

pub async fn delete_subject(state: &AppState, id: Uuid) -> Result<(), AppError> {
    let now: sea_orm::entity::prelude::DateTimeWithTimeZone = Utc::now().into();
    let deleted = repositories::soft_delete_subject(&state.db, id, now).await?;
    if !deleted {
        return Err(AppError::NotFound);
    }
    Ok(())
}

// ── Subjects helpers ───────────────────────────────────────────────────

fn validate_subject_request(req: &CreateSubjectRequest) -> Result<(), AppError> {
    let name = req.name.trim();
    if name.is_empty() {
        return Err(AppError::Validation("name is required".into()));
    }
    if name.chars().count() > 100 {
        return Err(AppError::Validation(
            "name must be at most 100 characters".into(),
        ));
    }
    if let Some(code) = req.code.as_deref()
        && code.chars().count() > 30
    {
        return Err(AppError::Validation(
            "code must be at most 30 characters".into(),
        ));
    }
    if let Some(order) = req.report_card_order
        && order <= 0
    {
        return Err(AppError::Validation(
            "report_card_order must be greater than 0".into(),
        ));
    }
    Ok(())
}

fn parse_grading_scale(s: Option<&str>) -> Result<GradingScaleType, AppError> {
    match s {
        None => Ok(GradingScaleType::Quantitative020),
        Some("quantitative_0_20") => Ok(GradingScaleType::Quantitative020),
        Some("qualitative_letters") => Ok(GradingScaleType::QualitativeLetters),
        Some(other) => Err(AppError::Validation(format!(
            "invalid default_grading_scale '{other}'"
        ))),
    }
}

fn translate_subject_db_err(e: AppError) -> AppError {
    if !is_unique_violation(e.db_ref()) {
        return e;
    }
    let name = constraint_name(e.db_ref()).unwrap_or("");
    let code = match name {
        "ux_subjects_code_active" => "subject_code_taken",
        "ux_subjects_name_active" => "subject_name_taken",
        _ => "subject_conflict",
    };
    AppError::Conflict {
        code,
        message: match code {
            "subject_code_taken" => "A subject with this code already exists.".into(),
            "subject_name_taken" => "A subject with this name already exists.".into(),
            _ => "Subject conflict.".into(),
        },
    }
}

trait DbErrExt {
    fn db_ref(&self) -> &sea_orm::DbErr;
}

impl DbErrExt for AppError {
    fn db_ref(&self) -> &sea_orm::DbErr {
        match self {
            AppError::Db(e) => e,
            _ => panic!("translate_subject_db_err called on non-Db error"),
        }
    }
}

fn to_subject_response(m: &subjects::Model) -> SubjectResponse {
    SubjectResponse {
        id: m.id,
        code: m.code.clone(),
        name: m.name.clone(),
        is_specialty: m.is_specialty,
        report_card_order: m.report_card_order,
        default_grading_scale: grading_scale_to_str(m.default_grading_scale.clone()),
        created_at: m.created_at,
        updated_at: m.updated_at,
    }
}

fn grading_scale_to_str(s: GradingScaleType) -> String {
    match s {
        GradingScaleType::Quantitative020 => "quantitative_0_20".to_string(),
        GradingScaleType::QualitativeLetters => "qualitative_letters".to_string(),
    }
}
