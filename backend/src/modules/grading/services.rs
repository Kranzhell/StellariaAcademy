use chrono::Utc;
use sea_orm::Set;
use sea_orm::prelude::Decimal;
use std::collections::HashMap;
use std::str::FromStr;
use uuid::Uuid;

use crate::core::errors::{AppError, constraint_name, is_unique_violation};
use crate::core::pagination::{Page, build_page};
use crate::core::state::AppState;
use crate::entities::sea_orm_active_enums::EvaluationStatus;
use crate::entities::{academic_terms, course_subjects, evaluations};
use crate::modules::grading::dto::*;
use crate::modules::grading::repositories;

// ── Evaluations ────────────────────────────────────────────────────────

pub async fn create_evaluation(
    state: &AppState,
    req: CreateEvaluationRequest,
) -> Result<EvaluationResponse, AppError> {
    validate_evaluation_request(&req)?;
    let status = match req.status.as_deref() {
        Some(s) => parse_evaluation_status(s)?,
        None => EvaluationStatus::Draft,
    };
    let weight = parse_evaluation_weight(req.weight_percentage)?;

    if repositories::find_course_subject_active(&state.db, req.course_subject_id)
        .await?
        .is_none()
    {
        return Err(AppError::Validation(
            "course_subject_id not found or deleted".into(),
        ));
    }
    if repositories::find_term_by_id(&state.db, req.term_id)
        .await?
        .is_none()
    {
        return Err(AppError::Validation("term_id not found".into()));
    }
    if let Some(ta_id) = req.teacher_assignment_id
        && repositories::find_teacher_assignment_active(&state.db, ta_id)
            .await?
            .is_none()
    {
        return Err(AppError::Validation(
            "teacher_assignment_id not found or deleted".into(),
        ));
    }

    // Validación de suma de pesos (best-effort, ver propuesta 0002).
    if let Some(w) = weight {
        let current =
            repositories::sum_active_weights(&state.db, req.course_subject_id, req.term_id, None)
                .await?;
        if (current + w) > Decimal::from(100) {
            return Err(AppError::Validation(format!(
                "weight_percentage would exceed 100 for course_subject_id+term_id (current sum: {current})"
            )));
        }
    }

    let now: sea_orm::entity::prelude::DateTimeWithTimeZone = Utc::now().into();

    let model = evaluations::ActiveModel {
        id: Set(Uuid::new_v4()),
        course_subject_id: Set(req.course_subject_id),
        term_id: Set(req.term_id),
        teacher_assignment_id: Set(req.teacher_assignment_id),
        evaluation_number: Set(req.evaluation_number),
        title: Set(req.title.clone()),
        description: Set(req.description.clone()),
        status: Set(status),
        weight_percentage: Set(weight),
        due_on: Set(req.due_on),
        created_by_employee_id: Set(None),
        published_at: Set(None),
        closed_at: Set(None),
        created_at: Set(now),
        updated_at: Set(now),
        deleted_at: Set(None),
    };

    let inserted = repositories::insert_evaluation(&state.db, model)
        .await
        .map_err(translate_evaluation_db_err)?;

    let eval = repositories::find_evaluation_by_id(&state.db, inserted.id)
        .await?
        .ok_or_else(|| AppError::Internal("evaluation not found after insert".into()))?;

    Ok(assemble_evaluation_response(&state.db, &eval, None, None).await)
}

pub async fn list_evaluations(
    state: &AppState,
    query: ListEvaluationsQuery,
) -> Result<Page<EvaluationResponse>, AppError> {
    let limit = query.pagination.effective_limit();
    let fetch_limit = (limit as u64).saturating_add(1);

    let cursor = match query.pagination.cursor.as_deref() {
        Some(c) => Some(crate::core::pagination::decode_cursor(c)?),
        None => None,
    };
    let status = match query.status.as_deref() {
        Some(s) => Some(parse_evaluation_status(s)?),
        None => None,
    };

    let rows = repositories::list_evaluations_paginated(
        &state.db,
        cursor,
        fetch_limit,
        query.course_subject_id,
        query.term_id,
        status,
    )
    .await?;

    let cs_ids: Vec<Uuid> = rows.iter().map(|r| r.course_subject_id).collect();
    let t_ids: Vec<Uuid> = rows.iter().map(|r| r.term_id).collect();
    let css = repositories::list_course_subjects_by_ids(&state.db, cs_ids).await?;
    let ts = repositories::list_terms_by_ids(&state.db, t_ids).await?;
    let cs_map: HashMap<Uuid, course_subjects::Model> =
        css.into_iter().map(|m| (m.id, m)).collect();
    let t_map: HashMap<Uuid, academic_terms::Model> = ts.into_iter().map(|m| (m.id, m)).collect();

    let responses: Vec<EvaluationResponse> = rows
        .iter()
        .map(|r| {
            let cs = cs_map.get(&r.course_subject_id);
            let t = t_map.get(&r.term_id);
            to_evaluation_response(r, cs, t)
        })
        .collect();

    Ok(build_page(responses, limit, |r| {
        (r.created_at.into(), r.id)
    }))
}

pub async fn get_evaluation(state: &AppState, id: Uuid) -> Result<EvaluationResponse, AppError> {
    let eval = repositories::find_evaluation_by_id(&state.db, id)
        .await?
        .ok_or(AppError::NotFound)?;
    Ok(assemble_evaluation_response(&state.db, &eval, None, None).await)
}

pub async fn delete_evaluation(state: &AppState, id: Uuid) -> Result<(), AppError> {
    let now: sea_orm::entity::prelude::DateTimeWithTimeZone = Utc::now().into();
    let deleted = repositories::soft_delete_evaluation(&state.db, id, now).await?;
    if !deleted {
        return Err(AppError::NotFound);
    }
    Ok(())
}

async fn assemble_evaluation_response(
    db: &sea_orm::DatabaseConnection,
    eval: &evaluations::Model,
    cs: Option<&course_subjects::Model>,
    t: Option<&academic_terms::Model>,
) -> EvaluationResponse {
    let cs = match cs {
        Some(v) => Some(v.clone()),
        None => repositories::find_course_subject_active(db, eval.course_subject_id)
            .await
            .ok()
            .flatten(),
    };
    let t = match t {
        Some(v) => Some(v.clone()),
        None => repositories::find_term_by_id(db, eval.term_id)
            .await
            .ok()
            .flatten(),
    };
    to_evaluation_response(eval, cs.as_ref(), t.as_ref())
}

// ── Evaluations helpers ───────────────────────────────────────────────

fn validate_evaluation_request(req: &CreateEvaluationRequest) -> Result<(), AppError> {
    if req.evaluation_number <= 0 {
        return Err(AppError::Validation(
            "evaluation_number must be greater than 0".into(),
        ));
    }
    let title = req.title.trim();
    if title.is_empty() {
        return Err(AppError::Validation("title is required".into()));
    }
    if title.chars().count() > 150 {
        return Err(AppError::Validation(
            "title must be at most 150 characters".into(),
        ));
    }
    Ok(())
}

fn parse_evaluation_status(s: &str) -> Result<EvaluationStatus, AppError> {
    match s {
        "draft" => Ok(EvaluationStatus::Draft),
        "published" => Ok(EvaluationStatus::Published),
        "closed" => Ok(EvaluationStatus::Closed),
        "cancelled" => Ok(EvaluationStatus::Cancelled),
        other => Err(AppError::Validation(format!(
            "invalid evaluation status '{other}'"
        ))),
    }
}

fn parse_evaluation_weight(value: Option<f64>) -> Result<Option<Decimal>, AppError> {
    match value {
        None => Ok(None),
        Some(v) if !(0.0..=100.0).contains(&v) => Err(AppError::Validation(
            "weight_percentage must be between 0 and 100".into(),
        )),
        Some(v) => Decimal::from_str(&format!("{v:.2}"))
            .map(Some)
            .map_err(|e| AppError::Internal(format!("decimal parse: {e}"))),
    }
}

fn translate_evaluation_db_err(e: AppError) -> AppError {
    if !is_unique_violation(e.db_ref()) {
        return e;
    }
    let name = constraint_name(e.db_ref()).unwrap_or("");
    let code = match name {
        "ux_evaluations_course_subject_term_number_active" => "evaluation_number_taken",
        _ => "evaluation_conflict",
    };
    AppError::Conflict {
        code,
        message: match code {
            "evaluation_number_taken" => {
                "An evaluation with this number already exists for the course subject and term."
                    .into()
            }
            _ => "Evaluation conflict.".into(),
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
            _ => panic!("translate_evaluation_db_err called on non-Db error"),
        }
    }
}

fn to_evaluation_response(
    m: &evaluations::Model,
    cs: Option<&course_subjects::Model>,
    t: Option<&academic_terms::Model>,
) -> EvaluationResponse {
    EvaluationResponse {
        id: m.id,
        course_subject_id: m.course_subject_id,
        term_id: m.term_id,
        teacher_assignment_id: m.teacher_assignment_id,
        evaluation_number: m.evaluation_number,
        title: m.title.clone(),
        description: m.description.clone(),
        status: evaluation_status_to_str(m.status.clone()),
        weight_percentage: m.weight_percentage.as_ref().map(|d| d.to_string()),
        due_on: m.due_on,
        published_at: m.published_at,
        closed_at: m.closed_at,
        created_at: m.created_at,
        updated_at: m.updated_at,
        course_subject: cs.map(|c| CourseSubjectEvalSummary {
            id: c.id,
            course_id: c.course_id,
            subject_id: c.subject_id,
        }),
        term: t.map(|t| TermEvalSummary {
            id: t.id,
            term_number: t.term_number,
            name: t.name.clone(),
        }),
    }
}

fn evaluation_status_to_str(s: EvaluationStatus) -> String {
    match s {
        EvaluationStatus::Draft => "draft".to_string(),
        EvaluationStatus::Published => "published".to_string(),
        EvaluationStatus::Closed => "closed".to_string(),
        EvaluationStatus::Cancelled => "cancelled".to_string(),
    }
}
