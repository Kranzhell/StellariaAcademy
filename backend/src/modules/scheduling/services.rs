use chrono::Utc;
use sea_orm::Set;
use uuid::Uuid;

use crate::core::errors::{AppError, constraint_name, is_unique_violation};
use crate::core::pagination::{Page, build_page};
use crate::core::state::AppState;
use crate::entities::classrooms;
use crate::modules::scheduling::dto::*;
use crate::modules::scheduling::repositories;

// ── Classrooms ──────────────────────────────────────────────────────────

pub async fn create_classroom(
    state: &AppState,
    req: CreateClassroomRequest,
) -> Result<ClassroomResponse, AppError> {
    validate_classroom_request(&req)?;

    let now: sea_orm::entity::prelude::DateTimeWithTimeZone = Utc::now().into();

    let model = classrooms::ActiveModel {
        id: Set(Uuid::new_v4()),
        code: Set(req.code.clone()),
        name: Set(req.name.clone()),
        capacity: Set(req.capacity),
        created_at: Set(now),
        updated_at: Set(now),
        deleted_at: Set(None),
    };

    let inserted = repositories::insert_classroom(&state.db, model)
        .await
        .map_err(translate_classroom_db_err)?;

    Ok(to_classroom_response(&inserted))
}

pub async fn list_classrooms(
    state: &AppState,
    query: ListClassroomsQuery,
) -> Result<Page<ClassroomResponse>, AppError> {
    let limit = query.pagination.effective_limit();
    let fetch_limit = (limit as u64).saturating_add(1);

    let cursor = match query.pagination.cursor.as_deref() {
        Some(c) => Some(crate::core::pagination::decode_cursor(c)?),
        None => None,
    };

    let rows = repositories::list_classrooms_paginated(&state.db, cursor, fetch_limit).await?;

    Ok(build_page(
        rows.into_iter()
            .map(|m| to_classroom_response(&m))
            .collect(),
        limit,
        |r| (r.created_at.into(), r.id),
    ))
}

pub async fn get_classroom(state: &AppState, id: Uuid) -> Result<ClassroomResponse, AppError> {
    let classroom = repositories::find_classroom_by_id(&state.db, id)
        .await?
        .ok_or(AppError::NotFound)?;
    Ok(to_classroom_response(&classroom))
}

pub async fn delete_classroom(state: &AppState, id: Uuid) -> Result<(), AppError> {
    let now: sea_orm::entity::prelude::DateTimeWithTimeZone = Utc::now().into();
    let deleted = repositories::soft_delete_classroom(&state.db, id, now).await?;
    if !deleted {
        return Err(AppError::NotFound);
    }
    Ok(())
}

// ── Classrooms helpers ──────────────────────────────────────────────────

fn validate_classroom_request(req: &CreateClassroomRequest) -> Result<(), AppError> {
    let code = req.code.trim();
    if code.is_empty() {
        return Err(AppError::Validation("code is required".into()));
    }
    if code.chars().count() > 30 {
        return Err(AppError::Validation(
            "code must be at most 30 characters".into(),
        ));
    }
    if let Some(name) = req.name.as_deref()
        && name.chars().count() > 100
    {
        return Err(AppError::Validation(
            "name must be at most 100 characters".into(),
        ));
    }
    if let Some(capacity) = req.capacity
        && capacity <= 0
    {
        return Err(AppError::Validation(
            "capacity must be greater than 0".into(),
        ));
    }
    Ok(())
}

fn translate_classroom_db_err(e: AppError) -> AppError {
    if !is_unique_violation(e.db_ref()) {
        return e;
    }
    let name = constraint_name(e.db_ref()).unwrap_or("");
    let code = match name {
        "classrooms_code_key" => "classroom_code_taken",
        _ => "classroom_conflict",
    };
    AppError::Conflict {
        code,
        message: match code {
            "classroom_code_taken" => "A classroom with this code already exists.".into(),
            _ => "Classroom conflict.".into(),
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
            _ => panic!("translate_classroom_db_err called on non-Db error"),
        }
    }
}

fn to_classroom_response(m: &classrooms::Model) -> ClassroomResponse {
    ClassroomResponse {
        id: m.id,
        code: m.code.clone(),
        name: m.name.clone(),
        capacity: m.capacity,
        created_at: m.created_at,
        updated_at: m.updated_at,
    }
}
