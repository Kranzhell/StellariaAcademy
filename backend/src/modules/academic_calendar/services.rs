use chrono::{NaiveDate, Utc};
use sea_orm::{ActiveModelTrait, Set, TransactionTrait};
use uuid::Uuid;

use crate::core::errors::{AppError, constraint_name, is_exclusion_violation, is_unique_violation};
use crate::core::pagination::{Page, build_page, decode_cursor};
use crate::core::state::AppState;
use crate::entities::sea_orm_active_enums::{AcademicStage, GradingScaleType};
use crate::entities::{academic_levels, academic_terms, school_years};
use crate::modules::academic_calendar::dto::*;
use crate::modules::academic_calendar::repositories;

/// Genera las fechas por defecto de los tres lapsos oficiales para un año
/// escolar que inicia en `year_start`. Sigue el Calendario Escolar MPPE
/// (lapso 1: 1 sep → 15 dic; lapso 2: 5 ene → 17 abr; lapso 3: 20 abr → 31 jul).
fn default_lapso_dates(year_start: i32) -> [(NaiveDate, NaiveDate); 3] {
    [
        (
            NaiveDate::from_ymd_opt(year_start, 9, 1)
                .expect("fecha de inicio del primer lapso siempre válida"),
            NaiveDate::from_ymd_opt(year_start, 12, 15)
                .expect("fecha de cierre del primer lapso siempre válida"),
        ),
        (
            NaiveDate::from_ymd_opt(year_start + 1, 1, 5)
                .expect("fecha de inicio del segundo lapso siempre válida"),
            NaiveDate::from_ymd_opt(year_start + 1, 4, 17)
                .expect("fecha de cierre del segundo lapso siempre válida"),
        ),
        (
            NaiveDate::from_ymd_opt(year_start + 1, 4, 20)
                .expect("fecha de inicio del tercer lapso siempre válida"),
            NaiveDate::from_ymd_opt(year_start + 1, 7, 31)
                .expect("fecha de cierre del tercer lapso siempre válida"),
        ),
    ]
}

// ── School years ──────────────────────────────────────────────────────

pub async fn create_school_year(
    state: &AppState,
    req: CreateSchoolYearRequest,
) -> Result<SchoolYearResponse, AppError> {
    validate_school_year_request(&req)?;

    let name = format!("{}-{}", req.year_start, req.year_start + 1);
    let code = format!("SY{}", req.year_start);
    let start_date = req
        .start_date
        .unwrap_or_else(|| default_lapso_dates(req.year_start)[0].0);
    let end_date = req
        .end_date
        .unwrap_or_else(|| default_lapso_dates(req.year_start)[2].1);

    // Decidir `is_current`: override explícito > derivación por fecha de hoy.
    let is_current = match req.override_is_current {
        Some(b) => b,
        None => {
            let today = Utc::now().date_naive();
            today >= start_date && today <= end_date
        }
    };

    let now: sea_orm::entity::prelude::DateTimeWithTimeZone = Utc::now().into();

    let txn = state.db.begin().await?;

    if is_current {
        repositories::clear_current_school_year(&txn).await?;
    }

    let lapsos = default_lapso_dates(req.year_start);
    let model = school_years::ActiveModel {
        id: Set(Uuid::new_v4()),
        code: Set(code.clone()),
        name: Set(name.clone()),
        start_date: Set(start_date),
        end_date: Set(end_date),
        is_current: Set(is_current),
        is_archived: Set(false),
        created_at: Set(now),
        updated_at: Set(now),
    };

    let inserted = repositories::insert_school_year(&txn, model)
        .await
        .map_err(|e| translate_school_year_db_err(e, &name, &code))?;

    // Auto-crear los 3 lapsos oficiales dentro de la misma transacción.
    for (idx, (lapso_start, lapso_end)) in lapsos.iter().enumerate() {
        let term_number = i16::try_from(idx + 1).expect("tres lapsos caben en i16");
        let term = academic_terms::ActiveModel {
            id: Set(Uuid::new_v4()),
            school_year_id: Set(inserted.id),
            term_number: Set(term_number),
            name: Set(Some(default_lapso_name(term_number))),
            start_date: Set(*lapso_start),
            end_date: Set(*lapso_end),
            is_open: Set(false),
            force_open: Set(false),
            is_default: Set(true),
            created_at: Set(now),
            updated_at: Set(now),
        };
        repositories::insert_academic_term(&txn, term)
            .await
            .map_err(|e| translate_academic_term_db_err(e, term_number))?;
    }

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

pub async fn update_school_year(
    state: &AppState,
    id: Uuid,
    req: UpdateSchoolYearRequest,
) -> Result<SchoolYearResponse, AppError> {
    let year = repositories::find_school_year_by_id(&state.db, id)
        .await?
        .ok_or(AppError::NotFound)?;

    if req.start_date.is_none() && req.end_date.is_none() && req.is_current.is_none() && req.is_archived.is_none() {
        return Ok(to_school_year_response(&year));
    }

    let new_start = req.start_date.unwrap_or(year.start_date);
    let new_end = req.end_date.unwrap_or(year.end_date);
    if new_end < new_start {
        return Err(AppError::Validation(
            "end_date must be greater than or equal to start_date".into(),
        ));
    }
    if req.is_archived.unwrap_or(year.is_archived) && req.is_current.unwrap_or(year.is_current) {
        return Err(AppError::Conflict {
            code: "current_and_archived",
            message: "An archived school year cannot be marked as current.".into(),
        });
    }

    let txn = state.db.begin().await?;

    let want_is_current = req.is_current.unwrap_or(year.is_current);
    if want_is_current && !year.is_current {
        repositories::clear_current_school_year(&txn).await?;
    }

    let now: sea_orm::entity::prelude::DateTimeWithTimeZone = Utc::now().into();
    let mut active: school_years::ActiveModel = year.into();
    active.start_date = Set(new_start);
    active.end_date = Set(new_end);
    active.is_current = Set(want_is_current);
    if let Some(archived) = req.is_archived {
        active.is_archived = Set(archived);
    }
    active.updated_at = Set(now);

    let updated = active
        .update(&txn)
        .await
        .map_err(|e| translate_school_year_db_err_plain(AppError::Db(e)))?;
    txn.commit().await?;

    Ok(to_school_year_response(&updated))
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

    let name = req
        .name
        .clone()
        .or_else(|| Some(default_lapso_name(req.term_number)));

    let model = academic_terms::ActiveModel {
        id: Set(Uuid::new_v4()),
        school_year_id: Set(school_year_id),
        term_number: Set(req.term_number),
        name: Set(name),
        start_date: Set(req.start_date),
        end_date: Set(req.end_date),
        is_open: Set(req.is_open),
        force_open: Set(req.force_open),
        is_default: Set(req.is_default),
        created_at: Set(now),
        updated_at: Set(now),
    };

    let inserted = repositories::insert_academic_term(&state.db, model)
        .await
        .map_err(|e| translate_academic_term_db_err(e, req.term_number))?;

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

pub async fn update_academic_term(
    state: &AppState,
    school_year_id: Uuid,
    term_id: Uuid,
    req: UpdateAcademicTermRequest,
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

    let new_start = req.start_date.unwrap_or(term.start_date);
    let new_end = req.end_date.unwrap_or(term.end_date);
    if new_end < new_start {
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

    let now: sea_orm::entity::prelude::DateTimeWithTimeZone = Utc::now().into();
    let mut active: academic_terms::ActiveModel = term.into();
    if let Some(name) = req.name.clone() {
        active.name = Set(Some(name));
    }
    active.start_date = Set(new_start);
    active.end_date = Set(new_end);
    if let Some(open) = req.is_open {
        active.is_open = Set(open);
    }
    if let Some(force) = req.force_open {
        active.force_open = Set(force);
    }
    active.updated_at = Set(now);

    let updated = active
        .update(&state.db)
        .await
        .map_err(|e| translate_academic_term_db_err(AppError::Db(e), 0))?;

    Ok(to_academic_term_response(&updated))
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
    let stage_order = stage_order_for(&stage);

    let model = academic_levels::ActiveModel {
        id: Set(Uuid::new_v4()),
        level_number: Set(req.level_number),
        name: Set(req.name.clone()),
        stage: Set(stage.clone()),
        default_grading_scale: Set(grading_scale),
        stage_order: Set(stage_order),
        is_active: Set(true),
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
    if !(2010..=2100).contains(&req.year_start) {
        return Err(AppError::Validation(
            "year_start must be between 2010 and 2100".into(),
        ));
    }
    if let (Some(start), Some(end)) = (req.start_date, req.end_date)
        && end < start
    {
        return Err(AppError::Validation(
            "end_date must be greater than or equal to start_date".into(),
        ));
    }
    Ok(())
}

fn validate_academic_term_request(req: &CreateAcademicTermRequest) -> Result<(), AppError> {
    if !(1..=3).contains(&req.term_number) {
        return Err(AppError::Validation(
            "term_number must be between 1 and 3".into(),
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
        "preschool" => Ok(AcademicStage::Preschool),
        "primary" => Ok(AcademicStage::Primary),
        "high_school" => Ok(AcademicStage::HighSchool),
        _ => Err(AppError::Validation(format!(
            "invalid stage '{s}' (expected preschool, primary, high_school)"
        ))),
    }
}

fn parse_grading_scale(s: &str) -> Result<GradingScaleType, AppError> {
    match s {
        "quantitative_1_20" => Ok(GradingScaleType::Quantitative1_20),
        "qualitative_letters_a_e" => Ok(GradingScaleType::QualitativeLettersAE),
        "qualitative_descriptive_ebra" => Ok(GradingScaleType::QualitativeDescriptiveEbra),
        _ => Err(AppError::Validation(format!(
            "invalid default_grading_scale '{s}' \
             (expected quantitative_1_20, qualitative_letters_a_e, qualitative_descriptive_ebra)"
        ))),
    }
}

fn stage_order_for(stage: &AcademicStage) -> i16 {
    match stage {
        AcademicStage::Preschool => 1,
        AcademicStage::Primary => 2,
        AcademicStage::HighSchool => 3,
    }
}

fn default_lapso_name(term_number: i16) -> String {
    match term_number {
        1 => "Primer Lapso".to_string(),
        2 => "Segundo Lapso".to_string(),
        3 => "Tercer Lapso".to_string(),
        _ => format!("Lapso {}", term_number),
    }
}

// ── Traducción de errores de DB ───────────────────────────────────────

fn translate_school_year_db_err(err: AppError, name: &str, code: &str) -> AppError {
    let AppError::Db(db_err) = &err else {
        return err;
    };
    if is_unique_violation(db_err) {
        match constraint_name(db_err) {
            Some("school_years_code_key") => {
                return AppError::Conflict {
                    code: "school_year_code_taken",
                    message: format!("A school year with code '{code}' already exists."),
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
            message: format!(
                "The date range overlaps with the existing school year '{name}'."
            ),
        };
    }
    err
}

fn translate_school_year_db_err_plain(err: AppError) -> AppError {
    let AppError::Db(db_err) = &err else {
        return err;
    };
    if is_unique_violation(db_err)
        && let Some("ux_school_years_one_current") = constraint_name(db_err)
    {
        return AppError::Conflict {
            code: "duplicate_current_year",
            message: "Another school year is already marked as current.".into(),
        };
    }
    if is_exclusion_violation(db_err) {
        return AppError::Conflict {
            code: "school_year_overlap",
            message: "The date range overlaps with an existing non-archived school year.".into(),
        };
    }
    err
}

fn translate_academic_term_db_err(err: AppError, term_number: i16) -> AppError {
    let AppError::Db(db_err) = &err else {
        return err;
    };
    if is_unique_violation(db_err)
        && let Some("ux_academic_terms_year_number") = constraint_name(db_err)
    {
        return AppError::Conflict {
            code: "term_number_taken",
            message: format!(
                "Term number {term_number} already exists in this school year."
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
        && let Some("ux_academic_levels_stage_level") = constraint_name(db_err)
    {
        return AppError::Conflict {
            code: "academic_level_taken",
            message: format!(
                "An academic level with stage '{}' and level_number {} already exists.",
                req.stage, req.level_number
            ),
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
        is_default: m.is_default,
    }
}

fn to_academic_level_response(m: &academic_levels::Model) -> AcademicLevelResponse {
    AcademicLevelResponse {
        id: m.id,
        level_number: m.level_number,
        name: m.name.clone(),
        stage: stage_to_string(&m.stage),
        default_grading_scale: grading_scale_to_string(&m.default_grading_scale),
        stage_order: m.stage_order,
        is_active: m.is_active,
    }
}

fn stage_to_string(s: &AcademicStage) -> String {
    match s {
        AcademicStage::Preschool => "preschool",
        AcademicStage::Primary => "primary",
        AcademicStage::HighSchool => "high_school",
    }
    .to_string()
}

fn grading_scale_to_string(g: &GradingScaleType) -> String {
    match g {
        GradingScaleType::Quantitative1_20 => "quantitative_1_20",
        GradingScaleType::QualitativeLettersAE => "qualitative_letters_a_e",
        GradingScaleType::QualitativeDescriptiveEbra => "qualitative_descriptive_ebra",
    }
    .to_string()
}
