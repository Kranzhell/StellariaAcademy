use chrono::Utc;
use sea_orm::{Set, TransactionTrait};
use uuid::Uuid;

use crate::core::errors::{AppError, constraint_name, is_exclusion_violation, is_unique_violation};
use crate::core::pagination::{Page, build_page, decode_cursor};
use crate::core::state::AppState;
use crate::entities::sea_orm_active_enums::{AcademicStage, GradingScaleType};
use crate::entities::{academic_levels, academic_terms, school_years};
use crate::modules::academic_calendar::dto::*;
use crate::modules::academic_calendar::repositories;

// ── School years ──────────────────────────────────────────────────────

pub async fn create_school_year(
    state: &AppState,
    req: CreateSchoolYearRequest,
) -> Result<SchoolYearResponse, AppError> {
    validate_school_year_request(&req)?;

    let now: sea_orm::entity::prelude::DateTimeWithTimeZone = Utc::now().into();

    let txn = state.db.begin().await?;

    // Si la solicitud marca is_current, desmarcar el año actual previo atómicamente.
    if req.is_current {
        repositories::clear_current_school_year(&txn).await?;
    }

    let model = school_years::ActiveModel {
        id: Set(Uuid::new_v4()),
        code: Set(req.code.clone()),
        name: Set(req.name.clone()),
        start_date: Set(req.start_date),
        end_date: Set(req.end_date),
        is_current: Set(req.is_current),
        is_archived: Set(false),
        created_at: Set(now),
        updated_at: Set(now),
    };

    let inserted = repositories::insert_school_year(&txn, model)
        .await
        .map_err(|e| translate_school_year_db_err(e, &req))?;

    txn.commit().await?;

    Ok(to_school_year_response(&inserted))
}

pub async fn list_school_years(
    state: &AppState,
    query: ListSchoolYearsQuery,
) -> Result<Page<SchoolYearResponse>, AppError> {
    let limit = query.pagination.effective_limit();
    let cursor = match query.pagination.cursor.as_deref() {
        Some(c) => Some(decode_cursor(c)?),
        None => None,
    };
    let rows =
        repositories::list_school_years_paginated(&state.db, cursor, u64::from(limit) + 1).await?;
    let page = build_page(rows, limit, |y| (y.created_at.with_timezone(&Utc), y.id));
    Ok(Page {
        items: page.items.iter().map(to_school_year_response).collect(),
        next_cursor: page.next_cursor,
    })
}

pub async fn get_school_year(state: &AppState, id: Uuid) -> Result<SchoolYearResponse, AppError> {
    let year = repositories::find_school_year_by_id(&state.db, id)
        .await?
        .ok_or(AppError::NotFound)?;
    Ok(to_school_year_response(&year))
}

// ── Academic terms ────────────────────────────────────────────────────

pub async fn create_academic_term(
    state: &AppState,
    school_year_id: Uuid,
    req: CreateAcademicTermRequest,
) -> Result<AcademicTermResponse, AppError> {
    validate_academic_term_request(&req)?;

    let now: sea_orm::entity::prelude::DateTimeWithTimeZone = Utc::now().into();

    // Verificar que el año escolar existe.
    let year = repositories::find_school_year_by_id(&state.db, school_year_id).await?;
    let _year = year.ok_or(AppError::NotFound)?;

    let model = academic_terms::ActiveModel {
        id: Set(Uuid::new_v4()),
        school_year_id: Set(school_year_id),
        term_number: Set(req.term_number),
        name: Set(req.name.clone()),
        start_date: Set(req.start_date),
        end_date: Set(req.end_date),
        is_open: Set(req.is_open),
        force_open: Set(req.force_open),
        created_at: Set(now),
        updated_at: Set(now),
    };

    let inserted = repositories::insert_academic_term(&state.db, model)
        .await
        .map_err(|e| translate_academic_term_db_err(e, &req))?;

    Ok(to_academic_term_response(&inserted))
}

pub async fn list_academic_terms(
    state: &AppState,
    school_year_id: Uuid,
    query: ListAcademicTermsQuery,
) -> Result<Page<AcademicTermResponse>, AppError> {
    let year = repositories::find_school_year_by_id(&state.db, school_year_id).await?;
    if year.is_none() {
        return Err(AppError::NotFound);
    }

    let limit = query.pagination.effective_limit();
    let cursor = match query.pagination.cursor.as_deref() {
        Some(c) => Some(decode_cursor(c)?),
        None => None,
    };
    let rows = repositories::list_terms_by_school_year_paginated(
        &state.db,
        school_year_id,
        cursor,
        u64::from(limit) + 1,
    )
    .await?;
    let page = build_page(rows, limit, |t| (t.created_at.with_timezone(&Utc), t.id));
    Ok(Page {
        items: page.items.iter().map(to_academic_term_response).collect(),
        next_cursor: page.next_cursor,
    })
}

pub async fn get_academic_term(
    state: &AppState,
    school_year_id: Uuid,
    term_id: Uuid,
) -> Result<AcademicTermResponse, AppError> {
    let year = repositories::find_school_year_by_id(&state.db, school_year_id).await?;
    if year.is_none() {
        return Err(AppError::NotFound);
    }
    let term = repositories::find_academic_term_by_id(&state.db, term_id)
        .await?
        .ok_or(AppError::NotFound)?;
    if term.school_year_id != school_year_id {
        return Err(AppError::NotFound);
    }
    Ok(to_academic_term_response(&term))
}

// ── Academic levels ───────────────────────────────────────────────────

pub async fn create_academic_level(
    state: &AppState,
    req: CreateAcademicLevelRequest,
) -> Result<AcademicLevelResponse, AppError> {
    let stage = parse_academic_stage(&req.stage)?;
    let grading_scale = parse_grading_scale(&req.default_grading_scale)?;

    if req.level_number <= 0 {
        return Err(AppError::Validation(
            "level_number must be greater than 0".into(),
        ));
    }
    if req.name.trim().is_empty() {
        return Err(AppError::Validation("name is required".into()));
    }
    if req.name.len() > 80 {
        return Err(AppError::Validation(
            "name must be at most 80 characters".into(),
        ));
    }

    let now: sea_orm::entity::prelude::DateTimeWithTimeZone = Utc::now().into();

    let model = academic_levels::ActiveModel {
        id: Set(Uuid::new_v4()),
        level_number: Set(req.level_number),
        name: Set(req.name.clone()),
        stage: Set(stage),
        default_grading_scale: Set(grading_scale),
        created_at: Set(now),
        updated_at: Set(now),
    };

    let inserted = repositories::insert_academic_level(&state.db, model)
        .await
        .map_err(|e| translate_academic_level_db_err(e, &req))?;

    Ok(to_academic_level_response(&inserted))
}

pub async fn list_academic_levels(
    state: &AppState,
    query: ListAcademicLevelsQuery,
) -> Result<Page<AcademicLevelResponse>, AppError> {
    let limit = query.pagination.effective_limit();
    let cursor = match query.pagination.cursor.as_deref() {
        Some(c) => Some(decode_cursor(c)?),
        None => None,
    };
    let rows =
        repositories::list_academic_levels_paginated(&state.db, cursor, u64::from(limit) + 1)
            .await?;
    let page = build_page(rows, limit, |l| (l.created_at.with_timezone(&Utc), l.id));
    Ok(Page {
        items: page.items.iter().map(to_academic_level_response).collect(),
        next_cursor: page.next_cursor,
    })
}

pub async fn get_academic_level(
    state: &AppState,
    id: Uuid,
) -> Result<AcademicLevelResponse, AppError> {
    let level = repositories::find_academic_level_by_id(&state.db, id)
        .await?
        .ok_or(AppError::NotFound)?;
    Ok(to_academic_level_response(&level))
}

// ── Validaciones ──────────────────────────────────────────────────────

fn validate_school_year_request(req: &CreateSchoolYearRequest) -> Result<(), AppError> {
    if req.code.trim().is_empty() {
        return Err(AppError::Validation("code is required".into()));
    }
    if req.code.len() > 20 {
        return Err(AppError::Validation(
            "code must be at most 20 characters".into(),
        ));
    }
    if req.name.trim().is_empty() {
        return Err(AppError::Validation("name is required".into()));
    }
    if req.name.len() > 100 {
        return Err(AppError::Validation(
            "name must be at most 100 characters".into(),
        ));
    }
    if req.end_date < req.start_date {
        return Err(AppError::Validation(
            "end_date must be greater than or equal to start_date".into(),
        ));
    }
    Ok(())
}

fn validate_academic_term_request(req: &CreateAcademicTermRequest) -> Result<(), AppError> {
    if !(1..=6).contains(&req.term_number) {
        return Err(AppError::Validation(
            "term_number must be between 1 and 6".into(),
        ));
    }
    if req.end_date < req.start_date {
        return Err(AppError::Validation(
            "end_date must be greater than or equal to start_date".into(),
        ));
    }
    if let Some(name) = req.name.as_deref()
        && name.len() > 50
    {
        return Err(AppError::Validation(
            "name must be at most 50 characters".into(),
        ));
    }
    Ok(())
}

fn parse_academic_stage(s: &str) -> Result<AcademicStage, AppError> {
    match s {
        "primary" => Ok(AcademicStage::Primary),
        "middle_general" => Ok(AcademicStage::MiddleGeneral),
        "high_school" => Ok(AcademicStage::HighSchool),
        "other" => Ok(AcademicStage::Other),
        _ => Err(AppError::Validation(format!(
            "invalid stage '{s}' (expected primary, middle_general, high_school, other)"
        ))),
    }
}

fn parse_grading_scale(s: &str) -> Result<GradingScaleType, AppError> {
    match s {
        "quantitative_0_20" => Ok(GradingScaleType::Quantitative020),
        "qualitative_letters" => Ok(GradingScaleType::QualitativeLetters),
        _ => Err(AppError::Validation(format!(
            "invalid default_grading_scale '{s}' (expected quantitative_0_20, qualitative_letters)"
        ))),
    }
}

// ── Traducción de errores de DB ───────────────────────────────────────

fn translate_school_year_db_err(err: AppError, req: &CreateSchoolYearRequest) -> AppError {
    let AppError::Db(db_err) = &err else {
        return err;
    };
    if is_unique_violation(db_err) {
        match constraint_name(db_err) {
            Some("school_years_code_key") => {
                return AppError::Conflict {
                    code: "school_year_code_taken",
                    message: format!("A school year with code '{}' already exists.", req.code),
                };
            }
            Some("ux_school_years_one_current") => {
                return AppError::Conflict {
                    code: "duplicate_current_year",
                    message: "Another school year is already marked as current.".into(),
                };
            }
            _ => {}
        }
    }
    if is_exclusion_violation(db_err) {
        return AppError::Conflict {
            code: "school_year_overlap",
            message: "The date range overlaps with an existing non-archived school year.".into(),
        };
    }
    err
}

fn translate_academic_term_db_err(err: AppError, req: &CreateAcademicTermRequest) -> AppError {
    let AppError::Db(db_err) = &err else {
        return err;
    };
    if is_unique_violation(db_err)
        && let Some("ux_academic_terms_year_number") = constraint_name(db_err)
    {
        return AppError::Conflict {
            code: "term_number_taken",
            message: format!(
                "Term number {} already exists in this school year.",
                req.term_number
            ),
        };
    }
    if is_exclusion_violation(db_err) {
        return AppError::Conflict {
            code: "term_overlap",
            message: "The date range overlaps with an existing term in this school year.".into(),
        };
    }
    err
}

fn translate_academic_level_db_err(err: AppError, req: &CreateAcademicLevelRequest) -> AppError {
    let AppError::Db(db_err) = &err else {
        return err;
    };
    if is_unique_violation(db_err)
        && let Some("academic_levels_level_number_key") = constraint_name(db_err)
    {
        return AppError::Conflict {
            code: "level_number_taken",
            message: format!("Level number {} already exists.", req.level_number),
        };
    }
    err
}

// ── Conversores a DTO de respuesta ────────────────────────────────────

fn to_school_year_response(m: &school_years::Model) -> SchoolYearResponse {
    SchoolYearResponse {
        id: m.id,
        code: m.code.clone(),
        name: m.name.clone(),
        start_date: m.start_date,
        end_date: m.end_date,
        is_current: m.is_current,
        is_archived: m.is_archived,
    }
}

fn to_academic_term_response(m: &academic_terms::Model) -> AcademicTermResponse {
    AcademicTermResponse {
        id: m.id,
        school_year_id: m.school_year_id,
        term_number: m.term_number,
        name: m.name.clone(),
        start_date: m.start_date,
        end_date: m.end_date,
        is_open: m.is_open,
        force_open: m.force_open,
    }
}

fn to_academic_level_response(m: &academic_levels::Model) -> AcademicLevelResponse {
    AcademicLevelResponse {
        id: m.id,
        level_number: m.level_number,
        name: m.name.clone(),
        stage: stage_to_string(&m.stage),
        default_grading_scale: grading_scale_to_string(&m.default_grading_scale),
    }
}

fn stage_to_string(s: &AcademicStage) -> String {
    match s {
        AcademicStage::Primary => "primary",
        AcademicStage::MiddleGeneral => "middle_general",
        AcademicStage::HighSchool => "high_school",
        AcademicStage::Other => "other",
    }
    .to_string()
}

fn grading_scale_to_string(g: &GradingScaleType) -> String {
    match g {
        GradingScaleType::Quantitative020 => "quantitative_0_20",
        GradingScaleType::QualitativeLetters => "qualitative_letters",
    }
    .to_string()
}
