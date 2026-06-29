use chrono::Utc;
use sea_orm::Set;
use std::collections::HashMap;
use uuid::Uuid;

use crate::core::errors::{AppError, constraint_name, is_unique_violation};
use crate::core::pagination::{Page, build_page};
use crate::core::state::AppState;
use crate::entities::sea_orm_active_enums::GradingScaleType;
use crate::entities::{course_subjects, courses, school_years, subjects};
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

// ── Courses ────────────────────────────────────────────────────────────

pub async fn create_course(
    state: &AppState,
    req: CreateCourseRequest,
) -> Result<CourseResponse, AppError> {
    validate_course_request(&req)?;

    if repositories::find_school_year_active(&state.db, req.school_year_id)
        .await?
        .is_none()
    {
        return Err(AppError::Validation(
            "school_year_id does not exist or is archived".into(),
        ));
    }
    if repositories::find_academic_level(&state.db, req.academic_level_id)
        .await?
        .is_none()
    {
        return Err(AppError::Validation(
            "academic_level_id does not exist".into(),
        ));
    }
    if let Some(teacher_id) = req.homeroom_teacher_id
        && repositories::find_employee_active(&state.db, teacher_id)
            .await?
            .is_none()
    {
        return Err(AppError::Validation(
            "homeroom_teacher_id is not an active employee".into(),
        ));
    }

    let now: sea_orm::entity::prelude::DateTimeWithTimeZone = Utc::now().into();

    let model = courses::ActiveModel {
        id: Set(Uuid::new_v4()),
        school_year_id: Set(req.school_year_id),
        academic_level_id: Set(req.academic_level_id),
        section: Set(req.section.clone()),
        homeroom_teacher_id: Set(req.homeroom_teacher_id),
        max_capacity: Set(req.max_capacity),
        created_at: Set(now),
        updated_at: Set(now),
        deleted_at: Set(None),
    };

    let inserted = repositories::insert_course(&state.db, model)
        .await
        .map_err(translate_course_db_err)?;

    let course = repositories::find_course_by_id(&state.db, inserted.id)
        .await?
        .ok_or_else(|| AppError::Internal("course not found after insert".into()))?;

    let sy = repositories::find_school_year_active(&state.db, course.school_year_id).await?;
    let al = repositories::find_academic_level(&state.db, course.academic_level_id).await?;
    Ok(to_course_response(&course, sy.as_ref(), al.as_ref()))
}

pub async fn list_courses(
    state: &AppState,
    query: ListCoursesQuery,
) -> Result<Page<CourseResponse>, AppError> {
    let limit = query.pagination.effective_limit();
    let fetch_limit = (limit as u64).saturating_add(1);

    let cursor = match query.pagination.cursor.as_deref() {
        Some(c) => Some(crate::core::pagination::decode_cursor(c)?),
        None => None,
    };

    let rows = repositories::list_courses_paginated(
        &state.db,
        cursor,
        fetch_limit,
        query.school_year_id,
        query.academic_level_id,
    )
    .await?;

    let sy_ids: Vec<Uuid> = rows.iter().map(|c| c.school_year_id).collect();
    let al_ids: Vec<Uuid> = rows.iter().map(|c| c.academic_level_id).collect();
    let sys = repositories::list_school_years_by_ids(&state.db, sy_ids).await?;
    let als = repositories::list_academic_levels_by_ids(&state.db, al_ids).await?;
    let sy_map: HashMap<Uuid, school_years::Model> = sys.into_iter().map(|y| (y.id, y)).collect();
    let al_map: HashMap<Uuid, _> = als.into_iter().map(|a| (a.id, a)).collect();

    let responses: Vec<CourseResponse> = rows
        .iter()
        .map(|c| {
            let sy = sy_map.get(&c.school_year_id);
            let al = al_map.get(&c.academic_level_id);
            to_course_response(c, sy, al)
        })
        .collect();

    Ok(build_page(responses, limit, |r| {
        (r.created_at.into(), r.id)
    }))
}

pub async fn get_course(state: &AppState, id: Uuid) -> Result<CourseResponse, AppError> {
    let course = repositories::find_course_by_id(&state.db, id)
        .await?
        .ok_or(AppError::NotFound)?;
    let sy = repositories::find_school_year_active(&state.db, course.school_year_id).await?;
    let al = repositories::find_academic_level(&state.db, course.academic_level_id).await?;
    Ok(to_course_response(&course, sy.as_ref(), al.as_ref()))
}

pub async fn delete_course(state: &AppState, id: Uuid) -> Result<(), AppError> {
    let now: sea_orm::entity::prelude::DateTimeWithTimeZone = Utc::now().into();
    let deleted = repositories::soft_delete_course(&state.db, id, now).await?;
    if !deleted {
        return Err(AppError::NotFound);
    }
    Ok(())
}

// ── Courses helpers ────────────────────────────────────────────────────

fn validate_course_request(req: &CreateCourseRequest) -> Result<(), AppError> {
    let section = req.section.trim();
    if section.is_empty() {
        return Err(AppError::Validation("section is required".into()));
    }
    if section.chars().count() > 10 {
        return Err(AppError::Validation(
            "section must be at most 10 characters".into(),
        ));
    }
    if req.max_capacity <= 0 {
        return Err(AppError::Validation(
            "max_capacity must be greater than 0".into(),
        ));
    }
    Ok(())
}

fn translate_course_db_err(e: AppError) -> AppError {
    if !is_unique_violation(e.db_ref()) {
        return e;
    }
    let name = constraint_name(e.db_ref()).unwrap_or("");
    let code = match name {
        "ux_courses_year_level_section_active" => "course_year_level_section_taken",
        _ => "course_conflict",
    };
    AppError::Conflict {
        code,
        message: match code {
            "course_year_level_section_taken" => {
                "A course with this section already exists for the school year and level.".into()
            }
            _ => "Course conflict.".into(),
        },
    }
}

fn to_course_response(
    m: &courses::Model,
    sy: Option<&school_years::Model>,
    al: Option<&crate::entities::academic_levels::Model>,
) -> CourseResponse {
    CourseResponse {
        id: m.id,
        school_year_id: m.school_year_id,
        academic_level_id: m.academic_level_id,
        section: m.section.clone(),
        homeroom_teacher_id: m.homeroom_teacher_id,
        max_capacity: m.max_capacity,
        created_at: m.created_at,
        updated_at: m.updated_at,
        school_year: sy.map(|y| SchoolYearSummary {
            id: y.id,
            code: y.code.clone(),
            name: y.name.clone(),
        }),
        academic_level: al.map(|a| AcademicLevelSummary {
            id: a.id,
            level_number: a.level_number,
            name: a.name.clone(),
        }),
    }
}

// ── Course subjects ────────────────────────────────────────────────────

pub async fn create_course_subject(
    state: &AppState,
    course_id: Uuid,
    req: CreateCourseSubjectRequest,
) -> Result<CourseSubjectResponse, AppError> {
    validate_course_subject_request(&req)?;

    if repositories::find_course_by_id(&state.db, course_id)
        .await?
        .is_none()
    {
        return Err(AppError::NotFound);
    }
    if repositories::find_subject_by_id(&state.db, req.subject_id)
        .await?
        .is_none()
    {
        return Err(AppError::Validation(
            "subject_id does not exist or is deleted".into(),
        ));
    }

    let grading_scale = parse_grading_scale(req.grading_scale.as_deref())?;
    let weekly_hours = req.weekly_hours.unwrap_or(0);

    let now: sea_orm::entity::prelude::DateTimeWithTimeZone = Utc::now().into();

    let model = course_subjects::ActiveModel {
        id: Set(Uuid::new_v4()),
        course_id: Set(course_id),
        subject_id: Set(req.subject_id),
        grading_scale: Set(grading_scale),
        weekly_hours: Set(weekly_hours),
        report_card_order: Set(req.report_card_order),
        created_at: Set(now),
        updated_at: Set(now),
        deleted_at: Set(None),
    };

    let inserted = repositories::insert_course_subject(&state.db, model)
        .await
        .map_err(translate_course_subject_db_err)?;

    let cs = repositories::find_course_subject(&state.db, inserted.id)
        .await?
        .ok_or_else(|| AppError::Internal("course_subject not found after insert".into()))?;
    let subject = repositories::find_subject_by_id(&state.db, cs.subject_id).await?;
    Ok(to_course_subject_response(&cs, subject.as_ref()))
}

pub async fn list_course_subjects(
    state: &AppState,
    course_id: Uuid,
    query: ListCourseSubjectsQuery,
) -> Result<Page<CourseSubjectResponse>, AppError> {
    if repositories::find_course_by_id(&state.db, course_id)
        .await?
        .is_none()
    {
        return Err(AppError::NotFound);
    }

    let limit = query.pagination.effective_limit();
    let fetch_limit = (limit as u64).saturating_add(1);

    let cursor = match query.pagination.cursor.as_deref() {
        Some(c) => Some(crate::core::pagination::decode_cursor(c)?),
        None => None,
    };

    let rows =
        repositories::list_course_subjects_paginated(&state.db, course_id, cursor, fetch_limit)
            .await?;

    let subject_ids: Vec<Uuid> = rows.iter().map(|cs| cs.subject_id).collect();
    let subjects = repositories::list_subjects_by_ids(&state.db, subject_ids).await?;
    let subject_map: HashMap<Uuid, subjects::Model> =
        subjects.into_iter().map(|s| (s.id, s)).collect();

    let responses: Vec<CourseSubjectResponse> = rows
        .iter()
        .map(|cs| {
            let s = subject_map.get(&cs.subject_id);
            to_course_subject_response(cs, s)
        })
        .collect();

    Ok(build_page(responses, limit, |r| {
        (r.created_at.into(), r.id)
    }))
}

pub async fn delete_course_subject(
    state: &AppState,
    course_id: Uuid,
    subject_id: Uuid,
) -> Result<(), AppError> {
    if repositories::find_course_by_id(&state.db, course_id)
        .await?
        .is_none()
    {
        return Err(AppError::NotFound);
    }
    let cs = repositories::find_course_subject_by_pair(&state.db, course_id, subject_id)
        .await?
        .ok_or(AppError::NotFound)?;

    let now: sea_orm::entity::prelude::DateTimeWithTimeZone = Utc::now().into();
    let deleted = repositories::soft_delete_course_subject(&state.db, cs.id, now).await?;
    if !deleted {
        return Err(AppError::NotFound);
    }
    Ok(())
}

// ── Course subjects helpers ────────────────────────────────────────────

fn validate_course_subject_request(req: &CreateCourseSubjectRequest) -> Result<(), AppError> {
    if let Some(hours) = req.weekly_hours
        && hours < 0
    {
        return Err(AppError::Validation(
            "weekly_hours must be greater than or equal to 0".into(),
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

fn translate_course_subject_db_err(e: AppError) -> AppError {
    if !is_unique_violation(e.db_ref()) {
        return e;
    }
    let name = constraint_name(e.db_ref()).unwrap_or("");
    let code = match name {
        "ux_course_subjects_course_subject_active" => "course_subject_already_in_course",
        _ => "course_subject_conflict",
    };
    AppError::Conflict {
        code,
        message: match code {
            "course_subject_already_in_course" => {
                "This subject is already assigned to the course.".into()
            }
            _ => "Course subject conflict.".into(),
        },
    }
}

fn to_course_subject_response(
    m: &course_subjects::Model,
    subject: Option<&subjects::Model>,
) -> CourseSubjectResponse {
    CourseSubjectResponse {
        id: m.id,
        course_id: m.course_id,
        subject_id: m.subject_id,
        grading_scale: grading_scale_to_str(m.grading_scale.clone()),
        weekly_hours: m.weekly_hours,
        report_card_order: m.report_card_order,
        created_at: m.created_at,
        updated_at: m.updated_at,
        subject: subject.map(|s| SubjectSummary {
            id: s.id,
            code: s.code.clone(),
            name: s.name.clone(),
        }),
    }
}
