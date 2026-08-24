use chrono::Utc;
use sea_orm::Set;
use sea_orm::prelude::Decimal;
use std::collections::HashMap;
use std::str::FromStr;
use uuid::Uuid;

use crate::core::errors::{AppError, constraint_name, is_unique_violation};
use crate::core::pagination::{Page, build_page};
use crate::core::state::AppState;
use crate::entities::sea_orm_active_enums::{
    AcademicStage, EmployeeType, EnrollmentStatus, GradingScaleType, TeacherAssignmentRole,
    TeacherAssignmentStatus,
};
use crate::entities::{
    course_subjects, courses, employees, enrollments, school_years, students, subjects,
    teacher_assignments,
};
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

pub async fn patch_subject(
    state: &AppState,
    id: Uuid,
    req: PatchSubjectRequest,
) -> Result<SubjectResponse, AppError> {
    // Validación anticipada: si llega name, debe ser no-vacío y ≤100 chars.
    if let Some(name) = req.name.as_deref() {
        let trimmed = name.trim();
        if trimmed.is_empty() {
            return Err(AppError::Validation("name must not be empty".into()));
        }
        if trimmed.chars().count() > 100 {
            return Err(AppError::Validation(
                "name must be at most 100 characters".into(),
            ));
        }
    }
    // Validación anticipada: report_card_order, si llega, debe ser > 0.
    if let Some(order) = req.report_card_order
        && order <= 0
    {
        return Err(AppError::Validation(
            "report_card_order must be greater than 0".into(),
        ));
    }
    // Validación anticipada: default_grading_scale, si llega, debe ser válido.
    let new_scale = if let Some(scale) = req.default_grading_scale.as_deref() {
        Some(parse_grading_scale(Some(scale))?)
    } else {
        None
    };

    let now: sea_orm::entity::prelude::DateTimeWithTimeZone = Utc::now().into();
    let updated = repositories::patch_subject(
        &state.db,
        id,
        req.code,
        req.name,
        req.is_specialty,
        req.report_card_order,
        new_scale,
        now,
    )
    .await
    .map_err(translate_subject_db_err)?;
    if !updated {
        return Err(AppError::NotFound);
    }
    let subject = repositories::find_subject_by_id(&state.db, id)
        .await?
        .ok_or(AppError::NotFound)?;
    Ok(to_subject_response(&subject))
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
        None => Ok(GradingScaleType::Quantitative1_20),
        Some("quantitative_1_20") => Ok(GradingScaleType::Quantitative1_20),
        Some("qualitative_letters_a_e") => Ok(GradingScaleType::QualitativeLettersAE),
        Some("qualitative_descriptive_ebra") => Ok(GradingScaleType::QualitativeDescriptiveEbra),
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
        GradingScaleType::Quantitative1_20 => "quantitative_1_20".to_string(),
        GradingScaleType::QualitativeLettersAE => "qualitative_letters_a_e".to_string(),
        GradingScaleType::QualitativeDescriptiveEbra => "qualitative_descriptive_ebra".to_string(),
    }
}

fn stage_to_str(s: AcademicStage) -> String {
    match s {
        AcademicStage::Preschool => "preschool".to_string(),
        AcademicStage::Primary => "primary".to_string(),
        AcademicStage::HighSchool => "high_school".to_string(),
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
        query.homeroom_teacher_id,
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

pub async fn patch_course(
    state: &AppState,
    id: Uuid,
    req: PatchCourseRequest,
) -> Result<CourseResponse, AppError> {
    // Validación anticipada: si llega max_capacity, debe ser > 0.
    if let Some(c) = req.max_capacity
        && c <= 0
    {
        return Err(AppError::Validation(
            "max_capacity must be greater than 0".into(),
        ));
    }

    // Validación anticipada: si llega un homeroom_teacher_id nuevo
    // (no-None), debe ser un empleado activo.
    if let Some(Some(teacher_id)) = req.homeroom_teacher_id
        && repositories::find_employee_active(&state.db, teacher_id)
            .await?
            .is_none()
    {
        return Err(AppError::Validation(
            "homeroom_teacher_id is not an active employee".into(),
        ));
    }

    let now: sea_orm::entity::prelude::DateTimeWithTimeZone = Utc::now().into();
    let updated = repositories::patch_course(
        &state.db,
        id,
        req.section,
        req.homeroom_teacher_id,
        req.max_capacity,
        now,
    )
    .await?;
    if !updated {
        return Err(AppError::NotFound);
    }

    let course = repositories::find_course_by_id(&state.db, id)
        .await?
        .ok_or(AppError::NotFound)?;
    let sy = repositories::find_school_year_active(&state.db, course.school_year_id).await?;
    let al = repositories::find_academic_level(&state.db, course.academic_level_id).await?;
    Ok(to_course_response(&course, sy.as_ref(), al.as_ref()))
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
            stage: stage_to_str(a.stage.clone()),
            default_grading_scale: grading_scale_to_str(a.default_grading_scale.clone()),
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

pub async fn patch_course_subject(
    state: &AppState,
    course_id: Uuid,
    subject_id: Uuid,
    req: PatchCourseSubjectRequest,
) -> Result<CourseSubjectResponse, AppError> {
    // Validación anticipada: weekly_hours, si llega, debe ser >= 0.
    if let Some(h) = req.weekly_hours
        && h < 0
    {
        return Err(AppError::Validation(
            "weekly_hours must be >= 0".into(),
        ));
    }
    // Validación anticipada: report_card_order, si llega, debe ser > 0.
    if let Some(o) = req.report_card_order
        && o <= 0
    {
        return Err(AppError::Validation(
            "report_card_order must be greater than 0".into(),
        ));
    }
    let new_scale = if let Some(scale) = req.grading_scale.as_deref() {
        Some(parse_grading_scale(Some(scale))?)
    } else {
        None
    };

    let cs = repositories::find_course_subject_by_pair(&state.db, course_id, subject_id)
        .await?
        .ok_or(AppError::NotFound)?;

    let now: sea_orm::entity::prelude::DateTimeWithTimeZone = Utc::now().into();
    let updated = repositories::patch_course_subject(
        &state.db,
        cs.id,
        new_scale,
        req.weekly_hours,
        req.report_card_order,
        now,
    )
    .await?;
    if !updated {
        return Err(AppError::NotFound);
    }

    let cs = repositories::find_course_subject(&state.db, cs.id)
        .await?
        .ok_or(AppError::NotFound)?;
    let subject = repositories::find_subject_by_id(&state.db, cs.subject_id).await?;
    Ok(to_course_subject_response(&cs, subject.as_ref()))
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

// ── Teacher assignments ────────────────────────────────────────────────

pub async fn create_teacher_assignment(
    state: &AppState,
    req: CreateTeacherAssignmentRequest,
) -> Result<TeacherAssignmentResponse, AppError> {
    let role = parse_teacher_role(req.role.as_deref())?;
    let status = parse_teacher_status(req.status.as_deref())?;
    let workload = parse_workload(req.workload_percentage)?;
    validate_teacher_assignment_dates(req.valid_from, req.valid_until)?;

    if repositories::find_course_subject(&state.db, req.course_subject_id)
        .await?
        .is_none()
    {
        return Err(AppError::Validation(
            "course_subject_id does not exist or is deleted".into(),
        ));
    }
    if repositories::find_employee_active(&state.db, req.employee_id)
        .await?
        .is_none()
    {
        return Err(AppError::Validation(
            "employee_id is not an active employee".into(),
        ));
    }

    let now: sea_orm::entity::prelude::DateTimeWithTimeZone = Utc::now().into();

    let model = teacher_assignments::ActiveModel {
        id: Set(Uuid::new_v4()),
        course_subject_id: Set(req.course_subject_id),
        employee_id: Set(req.employee_id),
        role: Set(role),
        status: Set(status),
        valid_from: Set(req.valid_from),
        valid_until: Set(req.valid_until),
        workload_percentage: Set(workload),
        created_at: Set(now),
        updated_at: Set(now),
        deleted_at: Set(None),
    };

    let inserted = repositories::insert_teacher_assignment(&state.db, model)
        .await
        .map_err(translate_teacher_assignment_db_err)?;

    let ta = repositories::find_teacher_assignment(&state.db, inserted.id)
        .await?
        .ok_or_else(|| AppError::Internal("teacher_assignment not found after insert".into()))?;
    assemble_teacher_assignment_response(&state.db, &ta).await
}

pub async fn list_teacher_assignments(
    state: &AppState,
    query: ListTeacherAssignmentsQuery,
) -> Result<Page<TeacherAssignmentResponse>, AppError> {
    let limit = query.pagination.effective_limit();
    let fetch_limit = (limit as u64).saturating_add(1);

    let cursor = match query.pagination.cursor.as_deref() {
        Some(c) => Some(crate::core::pagination::decode_cursor(c)?),
        None => None,
    };

    let rows = repositories::list_teacher_assignments_paginated(
        &state.db,
        cursor,
        fetch_limit,
        query.course_subject_id,
        query.employee_id,
    )
    .await?;

    let cs_ids: Vec<Uuid> = rows.iter().map(|r| r.course_subject_id).collect();
    let emp_ids: Vec<Uuid> = rows.iter().map(|r| r.employee_id).collect();
    let cs = repositories::list_course_subjects_by_ids(&state.db, cs_ids).await?;
    let emps = repositories::list_employees_by_ids(&state.db, emp_ids).await?;
    let cs_map: HashMap<Uuid, course_subjects::Model> = cs.into_iter().map(|m| (m.id, m)).collect();
    let emp_map: HashMap<Uuid, employees::Model> = emps.into_iter().map(|m| (m.id, m)).collect();

    let responses: Vec<TeacherAssignmentResponse> = rows
        .iter()
        .map(|r| {
            let cs = cs_map.get(&r.course_subject_id);
            let emp = emp_map.get(&r.employee_id);
            to_teacher_assignment_response(r, cs, emp)
        })
        .collect();

    Ok(build_page(responses, limit, |r| {
        (r.created_at.into(), r.id)
    }))
}

pub async fn get_teacher_assignment(
    state: &AppState,
    id: Uuid,
) -> Result<TeacherAssignmentResponse, AppError> {
    let ta = repositories::find_teacher_assignment(&state.db, id)
        .await?
        .ok_or(AppError::NotFound)?;
    assemble_teacher_assignment_response(&state.db, &ta).await
}

pub async fn delete_teacher_assignment(state: &AppState, id: Uuid) -> Result<(), AppError> {
    let now: sea_orm::entity::prelude::DateTimeWithTimeZone = Utc::now().into();
    let deleted = repositories::soft_delete_teacher_assignment(&state.db, id, now).await?;
    if !deleted {
        return Err(AppError::NotFound);
    }
    Ok(())
}

pub async fn patch_teacher_assignment(
    state: &AppState,
    id: Uuid,
    req: PatchTeacherAssignmentRequest,
) -> Result<TeacherAssignmentResponse, AppError> {
    let role = if let Some(r) = req.role.as_deref() {
        Some(parse_teacher_role(Some(r))?)
    } else {
        None
    };
    let status = if let Some(s) = req.status.as_deref() {
        Some(parse_teacher_status(Some(s))?)
    } else {
        None
    };
    let workload = if let Some(p) = req.workload_percentage {
        Some(parse_workload(Some(p))?)
    } else {
        None
    };
    validate_teacher_assignment_dates(req.valid_from, req.valid_until)?;

    let now: sea_orm::entity::prelude::DateTimeWithTimeZone = Utc::now().into();
    let updated = repositories::patch_teacher_assignment(
        &state.db,
        id,
        role,
        status,
        req.valid_from,
        req.valid_until,
        workload,
        now,
    )
    .await
    .map_err(translate_teacher_assignment_db_err)?;
    if !updated {
        return Err(AppError::NotFound);
    }

    let ta = repositories::find_teacher_assignment(&state.db, id)
        .await?
        .ok_or(AppError::NotFound)?;
    assemble_teacher_assignment_response(&state.db, &ta).await
}

async fn assemble_teacher_assignment_response(
    db: &sea_orm::DatabaseConnection,
    ta: &teacher_assignments::Model,
) -> Result<TeacherAssignmentResponse, AppError> {
    let cs = repositories::find_course_subject(db, ta.course_subject_id).await?;
    let emp = repositories::find_employee_active(db, ta.employee_id).await?;
    Ok(to_teacher_assignment_response(
        ta,
        cs.as_ref(),
        emp.as_ref(),
    ))
}

// ── Teacher assignments helpers ────────────────────────────────────────

fn parse_teacher_role(s: Option<&str>) -> Result<TeacherAssignmentRole, AppError> {
    match s {
        None => Ok(TeacherAssignmentRole::Primary),
        Some("primary") => Ok(TeacherAssignmentRole::Primary),
        Some("co_teacher") => Ok(TeacherAssignmentRole::CoTeacher),
        Some("assistant") => Ok(TeacherAssignmentRole::Assistant),
        Some("substitute") => Ok(TeacherAssignmentRole::Substitute),
        Some(other) => Err(AppError::Validation(format!("invalid role '{other}'"))),
    }
}

fn parse_teacher_status(s: Option<&str>) -> Result<TeacherAssignmentStatus, AppError> {
    match s {
        None => Ok(TeacherAssignmentStatus::Active),
        Some("active") => Ok(TeacherAssignmentStatus::Active),
        Some("inactive") => Ok(TeacherAssignmentStatus::Inactive),
        Some(other) => Err(AppError::Validation(format!("invalid status '{other}'"))),
    }
}

fn parse_workload(value: Option<f64>) -> Result<Decimal, AppError> {
    let v = value.unwrap_or(100.0);
    if !(0.0..=100.0).contains(&v) {
        return Err(AppError::Validation(
            "workload_percentage must be between 0 and 100".into(),
        ));
    }
    Decimal::from_str(&format!("{v:.2}"))
        .map_err(|e| AppError::Internal(format!("decimal parse: {e}")))
}

fn validate_teacher_assignment_dates(
    valid_from: Option<chrono::NaiveDate>,
    valid_until: Option<chrono::NaiveDate>,
) -> Result<(), AppError> {
    if let (Some(from), Some(until)) = (valid_from, valid_until)
        && until < from
    {
        return Err(AppError::Validation(
            "valid_until must be greater than or equal to valid_from".into(),
        ));
    }
    Ok(())
}

fn translate_teacher_assignment_db_err(e: AppError) -> AppError {
    if !is_unique_violation(e.db_ref()) {
        return e;
    }
    let name = constraint_name(e.db_ref()).unwrap_or("");
    let code = match name {
        "ux_teacher_assignments_one_primary_active" => "teacher_assignment_multiple_primary",
        "ux_teacher_assignments_no_duplicate_active" => "teacher_assignment_duplicate",
        _ => "teacher_assignment_conflict",
    };
    AppError::Conflict {
        code,
        message: match code {
            "teacher_assignment_multiple_primary" => {
                "There is already a primary teacher for this course subject.".into()
            }
            "teacher_assignment_duplicate" => {
                "This employee already has an active assignment with the same role for this course subject.".into()
            }
            _ => "Teacher assignment conflict.".into(),
        },
    }
}

fn to_teacher_assignment_response(
    m: &teacher_assignments::Model,
    cs: Option<&course_subjects::Model>,
    emp: Option<&employees::Model>,
) -> TeacherAssignmentResponse {
    TeacherAssignmentResponse {
        id: m.id,
        course_subject_id: m.course_subject_id,
        employee_id: m.employee_id,
        role: teacher_role_to_str(m.role.clone()),
        status: teacher_status_to_str(m.status.clone()),
        valid_from: m.valid_from,
        valid_until: m.valid_until,
        workload_percentage: m.workload_percentage.to_string(),
        created_at: m.created_at,
        updated_at: m.updated_at,
        course_subject: cs.map(|c| CourseSubjectSummary {
            id: c.id,
            course_id: c.course_id,
            subject_id: c.subject_id,
            grading_scale: grading_scale_to_str(c.grading_scale.clone()),
        }),
        employee: emp.map(|e| EmployeeSummary {
            id: e.id,
            employee_code: e.employee_code.clone(),
            employee_type: employee_type_to_str(e.employee_type.clone()),
        }),
    }
}

fn teacher_role_to_str(r: TeacherAssignmentRole) -> String {
    match r {
        TeacherAssignmentRole::Primary => "primary".to_string(),
        TeacherAssignmentRole::CoTeacher => "co_teacher".to_string(),
        TeacherAssignmentRole::Assistant => "assistant".to_string(),
        TeacherAssignmentRole::Substitute => "substitute".to_string(),
    }
}

fn teacher_status_to_str(s: TeacherAssignmentStatus) -> String {
    match s {
        TeacherAssignmentStatus::Active => "active".to_string(),
        TeacherAssignmentStatus::Inactive => "inactive".to_string(),
    }
}

fn employee_type_to_str(t: EmployeeType) -> String {
    match t {
        EmployeeType::Teacher => "teacher".to_string(),
        EmployeeType::Administrative => "administrative".to_string(),
        EmployeeType::Director => "director".to_string(),
        EmployeeType::Coordinator => "coordinator".to_string(),
    }
}

// ── Enrollments ────────────────────────────────────────────────────────

pub async fn create_enrollment(
    state: &AppState,
    req: CreateEnrollmentRequest,
) -> Result<EnrollmentResponse, AppError> {
    if repositories::find_student_active(&state.db, req.student_id)
        .await?
        .is_none()
    {
        return Err(AppError::Validation(
            "student_id does not exist or is deleted".into(),
        ));
    }
    if repositories::find_course_with_school_year(&state.db, req.course_id, req.school_year_id)
        .await?
        .is_none()
    {
        return Err(AppError::Validation(
            "course_id does not exist for the given school_year_id".into(),
        ));
    }

    let enrollment_date = req
        .enrollment_date
        .unwrap_or_else(|| chrono::Utc::now().date_naive());

    let now: sea_orm::entity::prelude::DateTimeWithTimeZone = Utc::now().into();

    let model = enrollments::ActiveModel {
        id: Set(Uuid::new_v4()),
        student_id: Set(req.student_id),
        school_year_id: Set(req.school_year_id),
        course_id: Set(req.course_id),
        status: Set(EnrollmentStatus::Active),
        enrollment_date: Set(enrollment_date),
        withdrawal_date: Set(None),
        created_at: Set(now),
        updated_at: Set(now),
        deleted_at: Set(None),
    };

    let inserted = repositories::insert_enrollment(&state.db, model)
        .await
        .map_err(translate_enrollment_db_err)?;

    let enr = repositories::find_enrollment_by_id(&state.db, inserted.id)
        .await?
        .ok_or_else(|| AppError::Internal("enrollment not found after insert".into()))?;
    assemble_enrollment_response(&state.db, &enr).await
}

pub async fn list_enrollments(
    state: &AppState,
    query: ListEnrollmentsQuery,
) -> Result<Page<EnrollmentResponse>, AppError> {
    let limit = query.pagination.effective_limit();
    let fetch_limit = (limit as u64).saturating_add(1);

    let cursor = match query.pagination.cursor.as_deref() {
        Some(c) => Some(crate::core::pagination::decode_cursor(c)?),
        None => None,
    };
    let status = query
        .status
        .as_deref()
        .map(parse_enrollment_status)
        .transpose()?;

    let rows = repositories::list_enrollments_paginated(
        &state.db,
        cursor,
        fetch_limit,
        query.student_id,
        query.school_year_id,
        query.course_id,
        status,
    )
    .await?;

    let student_ids: Vec<Uuid> = rows.iter().map(|r| r.student_id).collect();
    let course_ids: Vec<Uuid> = rows.iter().map(|r| r.course_id).collect();
    let sts = repositories::list_students_by_ids(&state.db, student_ids).await?;
    let crs = repositories::list_courses_by_ids(&state.db, course_ids).await?;
    let st_map: HashMap<Uuid, students::Model> = sts.into_iter().map(|s| (s.id, s)).collect();
    let c_map: HashMap<Uuid, courses::Model> = crs.into_iter().map(|c| (c.id, c)).collect();

    let responses: Vec<EnrollmentResponse> = rows
        .iter()
        .map(|r| {
            let s = st_map.get(&r.student_id);
            let c = c_map.get(&r.course_id);
            to_enrollment_response(r, s, c)
        })
        .collect();

    Ok(build_page(responses, limit, |r| {
        (r.created_at.into(), r.id)
    }))
}

pub async fn get_enrollment(state: &AppState, id: Uuid) -> Result<EnrollmentResponse, AppError> {
    let enr = repositories::find_enrollment_by_id(&state.db, id)
        .await?
        .ok_or(AppError::NotFound)?;
    assemble_enrollment_response(&state.db, &enr).await
}

pub async fn patch_enrollment(
    state: &AppState,
    id: Uuid,
    req: UpdateEnrollmentStatusRequest,
) -> Result<EnrollmentResponse, AppError> {
    let current = repositories::find_enrollment_by_id(&state.db, id)
        .await?
        .ok_or(AppError::NotFound)?;
    let new_status = parse_enrollment_status(&req.status)?;
    validate_enrollment_transition(
        current.status.clone(),
        new_status.clone(),
        req.withdrawal_date,
        current.enrollment_date,
    )?;

    let now: sea_orm::entity::prelude::DateTimeWithTimeZone = Utc::now().into();
    let updated =
        repositories::update_enrollment_status(&state.db, id, new_status, req.withdrawal_date, now)
            .await
            .map_err(translate_enrollment_db_err)?;
    if !updated {
        return Err(AppError::NotFound);
    }
    let enr = repositories::find_enrollment_by_id(&state.db, id)
        .await?
        .ok_or(AppError::NotFound)?;
    assemble_enrollment_response(&state.db, &enr).await
}

pub async fn delete_enrollment(state: &AppState, id: Uuid) -> Result<(), AppError> {
    let now: sea_orm::entity::prelude::DateTimeWithTimeZone = Utc::now().into();
    let deleted = repositories::soft_delete_enrollment(&state.db, id, now).await?;
    if !deleted {
        return Err(AppError::NotFound);
    }
    Ok(())
}

async fn assemble_enrollment_response(
    db: &sea_orm::DatabaseConnection,
    enr: &enrollments::Model,
) -> Result<EnrollmentResponse, AppError> {
    let s = repositories::find_student_active(db, enr.student_id).await?;
    let c = repositories::find_course_by_id(db, enr.course_id).await?;
    Ok(to_enrollment_response(enr, s.as_ref(), c.as_ref()))
}

// ── Enrollments helpers ────────────────────────────────────────────────

fn parse_enrollment_status(s: &str) -> Result<EnrollmentStatus, AppError> {
    match s {
        "active" => Ok(EnrollmentStatus::Active),
        "withdrawn" => Ok(EnrollmentStatus::Withdrawn),
        "transferred" => Ok(EnrollmentStatus::Transferred),
        "promoted" => Ok(EnrollmentStatus::Promoted),
        "repeating" => Ok(EnrollmentStatus::Repeating),
        "graduated" => Ok(EnrollmentStatus::Graduated),
        "cancelled" => Ok(EnrollmentStatus::Cancelled),
        other => Err(AppError::Validation(format!(
            "invalid enrollment status '{other}'"
        ))),
    }
}

fn is_terminal_status(s: &EnrollmentStatus) -> bool {
    matches!(
        s,
        EnrollmentStatus::Withdrawn
            | EnrollmentStatus::Transferred
            | EnrollmentStatus::Graduated
            | EnrollmentStatus::Cancelled
    )
}

fn validate_enrollment_transition(
    current: EnrollmentStatus,
    new: EnrollmentStatus,
    withdrawal_date: Option<chrono::NaiveDate>,
    enrollment_date: chrono::NaiveDate,
) -> Result<(), AppError> {
    if is_terminal_status(&current) {
        return Err(AppError::Conflict {
            code: "enrollment_invalid_status_transition",
            message: format!(
                "Cannot transition from terminal status '{}' to '{}'.",
                enrollment_status_to_str(current),
                enrollment_status_to_str(new.clone())
            ),
        });
    }
    if current == new {
        return Err(AppError::Validation(format!(
            "enrollment is already in status '{}'",
            enrollment_status_to_str(current)
        )));
    }
    if new == EnrollmentStatus::Withdrawn {
        let wd = withdrawal_date.ok_or_else(|| {
            AppError::Validation(
                "withdrawal_date is required when transitioning to 'withdrawn'".into(),
            )
        })?;
        if wd < enrollment_date {
            return Err(AppError::Validation(
                "withdrawal_date must be greater than or equal to enrollment_date".into(),
            ));
        }
    }
    Ok(())
}

fn translate_enrollment_db_err(e: AppError) -> AppError {
    if !is_unique_violation(e.db_ref()) {
        return e;
    }
    let name = constraint_name(e.db_ref()).unwrap_or("");
    let code = match name {
        "ux_enrollments_one_current_per_student_year" => "enrollment_already_exists",
        "ux_enrollments_student_course_active" => "enrollment_already_exists",
        _ => "enrollment_conflict",
    };
    AppError::Conflict {
        code,
        message: "The student already has an active enrollment for this school year or course."
            .into(),
    }
}

fn to_enrollment_response(
    m: &enrollments::Model,
    s: Option<&students::Model>,
    c: Option<&courses::Model>,
) -> EnrollmentResponse {
    EnrollmentResponse {
        id: m.id,
        student_id: m.student_id,
        school_year_id: m.school_year_id,
        course_id: m.course_id,
        status: enrollment_status_to_str(m.status.clone()),
        enrollment_date: m.enrollment_date,
        withdrawal_date: m.withdrawal_date,
        created_at: m.created_at,
        updated_at: m.updated_at,
        student: s.map(|st| EnrollmentStudentSummary {
            id: st.id,
            student_code: st.student_code.clone(),
        }),
        course: c.map(|co| EnrollmentCourseSummary {
            id: co.id,
            section: co.section.clone(),
            school_year_id: co.school_year_id,
            academic_level_id: co.academic_level_id,
        }),
    }
}

fn enrollment_status_to_str(s: EnrollmentStatus) -> String {
    match s {
        EnrollmentStatus::Active => "active".to_string(),
        EnrollmentStatus::Withdrawn => "withdrawn".to_string(),
        EnrollmentStatus::Transferred => "transferred".to_string(),
        EnrollmentStatus::Promoted => "promoted".to_string(),
        EnrollmentStatus::Repeating => "repeating".to_string(),
        EnrollmentStatus::Graduated => "graduated".to_string(),
        EnrollmentStatus::Cancelled => "cancelled".to_string(),
    }
}
