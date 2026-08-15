use chrono::Utc;
use sea_orm::Set;
use std::collections::HashMap;
use uuid::Uuid;

use crate::core::errors::{AppError, constraint_name, is_exclusion_violation, is_unique_violation};
use crate::core::pagination::{Page, build_page};
use crate::core::scope::TeacherScope;
use crate::core::state::AppState;
use crate::entities::sea_orm_active_enums::{TeacherAssignmentRole, TeacherAssignmentStatus};
use crate::entities::{
    academic_terms, classrooms, course_subjects, courses, schedule_slots, school_years,
    teacher_assignments,
};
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

pub async fn patch_classroom(
    state: &AppState,
    id: Uuid,
    req: PatchClassroomRequest,
) -> Result<ClassroomResponse, AppError> {
    // Validación anticipada: code no vacío y ≤30 chars si llega.
    if let Some(code) = req.code.as_deref() {
        let trimmed = code.trim();
        if trimmed.is_empty() {
            return Err(AppError::Validation("code must not be empty".into()));
        }
        if trimmed.chars().count() > 30 {
            return Err(AppError::Validation(
                "code must be at most 30 characters".into(),
            ));
        }
    }
    if let Some(Some(capacity)) = req.capacity
        && capacity <= 0
    {
        return Err(AppError::Validation(
            "capacity must be greater than 0".into(),
        ));
    }

    let now: sea_orm::entity::prelude::DateTimeWithTimeZone = Utc::now().into();
    let updated = repositories::patch_classroom(
        &state.db,
        id,
        req.code,
        req.name,
        req.capacity,
        now,
    )
    .await
    .map_err(translate_classroom_db_err)?;
    if !updated {
        return Err(AppError::NotFound);
    }
    let classroom = repositories::find_classroom_by_id(&state.db, id)
        .await?
        .ok_or(AppError::NotFound)?;
    Ok(to_classroom_response(&classroom))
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

// ── Schedule slots ─────────────────────────────────────────────────────

pub async fn create_schedule_slot(
    state: &AppState,
    req: CreateScheduleSlotRequest,
) -> Result<ScheduleSlotResponse, AppError> {
    validate_schedule_slot_request(&req)?;

    // 1. school_year existe
    let school_year = repositories::find_school_year_active(&state.db, req.school_year_id)
        .await?
        .ok_or_else(|| AppError::Validation("school_year_id not found".into()))?;

    // 2. term (opcional) pertenece al school_year
    let term = match req.term_id {
        Some(tid) => Some(
            repositories::find_term_belonging_to_school_year(&state.db, tid, req.school_year_id)
                .await?
                .ok_or_else(|| {
                    AppError::Validation(
                        "term_id does not belong to the given school_year_id".into(),
                    )
                })?,
        ),
        None => None,
    };

    // 3. course existe y pertenece al school_year
    let course =
        repositories::find_course_with_school_year(&state.db, req.course_id, req.school_year_id)
            .await?
            .ok_or_else(|| {
                AppError::Validation("course_id not found for the given school_year_id".into())
            })?;

    // 4. course_subject pertenece al course
    let course_subject = repositories::find_course_subject_in_course(
        &state.db,
        req.course_subject_id,
        req.course_id,
    )
    .await?
    .ok_or_else(|| AppError::Conflict {
        code: "schedule_fk_inconsistent",
        message: "course_subject_id does not belong to the given course_id".into(),
    })?;

    // 5. teacher_assignment existe y corresponde al course_subject
    let teacher_assignment =
        repositories::find_teacher_assignment(&state.db, req.teacher_assignment_id)
            .await?
            .ok_or_else(|| AppError::Validation("teacher_assignment_id not found".into()))?;

    if teacher_assignment.course_subject_id != course_subject.id {
        return Err(AppError::Conflict {
            code: "schedule_fk_inconsistent",
            message: "teacher_assignment_id does not correspond to the given course_subject_id"
                .into(),
        });
    }

    // teacher_assignment.employee_id es el teacher_employee_id que la
    // columna denormalizada debe tener.
    let teacher_employee_id = teacher_assignment.employee_id;

    // 6. classroom (opcional) existe
    if let Some(cid) = req.classroom_id
        && repositories::find_classroom_by_id(&state.db, cid)
            .await?
            .is_none()
    {
        return Err(AppError::Validation(
            "classroom_id not found or deleted".into(),
        ));
    }

    let now: sea_orm::entity::prelude::DateTimeWithTimeZone = Utc::now().into();

    let model = schedule_slots::ActiveModel {
        id: Set(Uuid::new_v4()),
        school_year_id: Set(req.school_year_id),
        term_id: Set(req.term_id),
        course_id: Set(req.course_id),
        course_subject_id: Set(req.course_subject_id),
        teacher_assignment_id: Set(req.teacher_assignment_id),
        teacher_employee_id: Set(teacher_employee_id),
        classroom_id: Set(req.classroom_id),
        day_of_week: Set(req.day_of_week),
        starts_at: Set(req.starts_at),
        ends_at: Set(req.ends_at),
        created_at: Set(now),
        updated_at: Set(now),
        deleted_at: Set(None),
    };

    let inserted = repositories::insert_schedule_slot(&state.db, model)
        .await
        .map_err(translate_schedule_slot_db_err)?;

    let slot = repositories::find_schedule_slot_by_id(&state.db, inserted.id)
        .await?
        .ok_or_else(|| AppError::Internal("schedule_slot not found after insert".into()))?;

    assemble_schedule_slot_response(
        &state.db,
        &slot,
        Some(&school_year),
        term.as_ref(),
        Some(&course),
        Some(&course_subject),
        Some(&teacher_assignment),
    )
    .await
}

pub async fn list_schedule_slots(
    state: &AppState,
    query: ListScheduleSlotsQuery,
    scope: Option<&TeacherScope>,
) -> Result<Page<ScheduleSlotResponse>, AppError> {
    let limit = query.pagination.effective_limit();
    let fetch_limit = (limit as u64).saturating_add(1);

    let cursor = match query.pagination.cursor.as_deref() {
        Some(c) => Some(crate::core::pagination::decode_cursor(c)?),
        None => None,
    };

    let scope_ids = scope.and_then(|s| {
        if s.is_teacher() {
            // ADR-0009 D4: schedule_slots dentro de la superficie del
            // filtro, sin homeroom-view (ADR-0010 D5-bis deja schedule
            // explícitamente fuera).
            Some(s.read_course_subject_ids_no_homeroom())
        } else {
            None
        }
    });
    let scope_ref = scope_ids.as_deref();

    let rows = repositories::list_schedule_slots_paginated(
        &state.db,
        cursor,
        fetch_limit,
        query.school_year_id,
        query.term_id,
        query.course_id,
        query.teacher_employee_id,
        query.classroom_id,
        query.day_of_week,
        scope_ref,
    )
    .await?;

    let sy_ids: Vec<Uuid> = rows.iter().map(|r| r.school_year_id).collect();
    let term_ids: Vec<Uuid> = rows.iter().filter_map(|r| r.term_id).collect();
    let course_ids: Vec<Uuid> = rows.iter().map(|r| r.course_id).collect();
    let cs_ids: Vec<Uuid> = rows.iter().map(|r| r.course_subject_id).collect();
    let ta_ids: Vec<Uuid> = rows.iter().map(|r| r.teacher_assignment_id).collect();
    let cr_ids: Vec<Uuid> = rows.iter().filter_map(|r| r.classroom_id).collect();

    let sys = repositories::list_school_years_by_ids(&state.db, sy_ids).await?;
    let terms = repositories::list_terms_by_ids(&state.db, term_ids).await?;
    let crs = repositories::list_courses_by_ids(&state.db, course_ids).await?;
    let css = repositories::list_course_subjects_by_ids(&state.db, cs_ids).await?;
    let tas = repositories::list_teacher_assignments_by_ids(&state.db, ta_ids).await?;
    let cls = repositories::list_classrooms_by_ids(&state.db, cr_ids).await?;

    let sy_map: HashMap<Uuid, school_years::Model> = sys.into_iter().map(|m| (m.id, m)).collect();
    let term_map: HashMap<Uuid, academic_terms::Model> =
        terms.into_iter().map(|m| (m.id, m)).collect();
    let c_map: HashMap<Uuid, courses::Model> = crs.into_iter().map(|m| (m.id, m)).collect();
    let cs_map: HashMap<Uuid, course_subjects::Model> =
        css.into_iter().map(|m| (m.id, m)).collect();
    let ta_map: HashMap<Uuid, teacher_assignments::Model> =
        tas.into_iter().map(|m| (m.id, m)).collect();
    let cl_map: HashMap<Uuid, classrooms::Model> = cls.into_iter().map(|m| (m.id, m)).collect();

    let responses: Vec<ScheduleSlotResponse> = rows
        .iter()
        .map(|r| {
            let sy = sy_map.get(&r.school_year_id);
            let term = r.term_id.and_then(|t| term_map.get(&t));
            let c = c_map.get(&r.course_id);
            let cs = cs_map.get(&r.course_subject_id);
            let ta = ta_map.get(&r.teacher_assignment_id);
            let cl = r.classroom_id.and_then(|c| cl_map.get(&c));
            to_schedule_slot_response(r, sy, term, c, cs, ta, cl)
        })
        .collect();

    Ok(build_page(responses, limit, |r| {
        (r.created_at.into(), r.id)
    }))
}

pub async fn get_schedule_slot(
    state: &AppState,
    id: Uuid,
    scope: Option<&TeacherScope>,
) -> Result<ScheduleSlotResponse, AppError> {
    let slot = repositories::find_schedule_slot_by_id(&state.db, id)
        .await?
        .ok_or(AppError::NotFound)?;
    if let Some(s) = scope
        && s.is_teacher()
        && !s.base_course_subject_ids.contains(&slot.course_subject_id)
    {
        // ADR-0009 D4: schedule_slots no goza de homeroom-view.
        return Err(AppError::NotFound);
    }
    assemble_schedule_slot_response(&state.db, &slot, None, None, None, None, None).await
}

pub async fn delete_schedule_slot(state: &AppState, id: Uuid) -> Result<(), AppError> {
    let now: sea_orm::entity::prelude::DateTimeWithTimeZone = Utc::now().into();
    let deleted = repositories::soft_delete_schedule_slot(&state.db, id, now).await?;
    if !deleted {
        return Err(AppError::NotFound);
    }
    Ok(())
}

pub async fn patch_schedule_slot(
    state: &AppState,
    id: Uuid,
    req: PatchScheduleSlotRequest,
) -> Result<ScheduleSlotResponse, AppError> {
    // Validación anticipada: day_of_week 1..=7 si llega.
    if let Some(d) = req.day_of_week
        && !(1..=7).contains(&d)
    {
        return Err(AppError::Validation(
            "day_of_week must be between 1 (monday) and 7 (sunday)".into(),
        ));
    }
    // Validación anticipada: ends_at > starts_at si llegan ambos.
    if let (Some(s), Some(e)) = (req.starts_at, req.ends_at)
        && e <= s
    {
        return Err(AppError::Validation(
            "ends_at must be greater than starts_at".into(),
        ));
    }

    let now: sea_orm::entity::prelude::DateTimeWithTimeZone = Utc::now().into();
    let updated = repositories::patch_schedule_slot(
        &state.db,
        id,
        req.term_id,
        req.classroom_id,
        req.day_of_week,
        req.starts_at,
        req.ends_at,
        now,
    )
    .await
    .map_err(translate_schedule_slot_db_err)?;
    if !updated {
        return Err(AppError::NotFound);
    }
    let slot = repositories::find_schedule_slot_by_id(&state.db, id)
        .await?
        .ok_or(AppError::NotFound)?;
    assemble_schedule_slot_response(&state.db, &slot, None, None, None, None, None).await
}

async fn assemble_schedule_slot_response(
    db: &sea_orm::DatabaseConnection,
    slot: &schedule_slots::Model,
    sy: Option<&school_years::Model>,
    term: Option<&academic_terms::Model>,
    c: Option<&courses::Model>,
    cs: Option<&course_subjects::Model>,
    ta: Option<&teacher_assignments::Model>,
) -> Result<ScheduleSlotResponse, AppError> {
    let sy = match sy {
        Some(s) => Some(s.clone()),
        None => repositories::find_school_year_active(db, slot.school_year_id).await?,
    };
    let term = match term {
        Some(t) => Some(t.clone()),
        None => match slot.term_id {
            Some(tid) => {
                repositories::find_term_belonging_to_school_year(db, tid, slot.school_year_id)
                    .await?
            }
            None => None,
        },
    };
    let c = match c {
        Some(v) => Some(v.clone()),
        None => repositories::find_course_by_id(db, slot.course_id).await?,
    };
    let cs = match cs {
        Some(v) => Some(v.clone()),
        None => repositories::find_course_subject(db, slot.course_subject_id).await?,
    };
    let ta = match ta {
        Some(v) => Some(v.clone()),
        None => repositories::find_teacher_assignment(db, slot.teacher_assignment_id).await?,
    };
    let cl = match slot.classroom_id {
        Some(cid) => repositories::find_classroom_by_id(db, cid).await?,
        None => None,
    };
    Ok(to_schedule_slot_response(
        slot,
        sy.as_ref(),
        term.as_ref(),
        c.as_ref(),
        cs.as_ref(),
        ta.as_ref(),
        cl.as_ref(),
    ))
}

// ── Schedule slots helpers ─────────────────────────────────────────────

fn validate_schedule_slot_request(req: &CreateScheduleSlotRequest) -> Result<(), AppError> {
    if !(1..=7).contains(&req.day_of_week) {
        return Err(AppError::Validation(
            "day_of_week must be between 1 and 7".into(),
        ));
    }
    if req.ends_at <= req.starts_at {
        return Err(AppError::Validation(
            "ends_at must be greater than starts_at".into(),
        ));
    }
    Ok(())
}

fn translate_schedule_slot_db_err(e: AppError) -> AppError {
    if is_exclusion_violation(e.db_ref()) {
        let name = constraint_name(e.db_ref()).unwrap_or("");
        let code = match name {
            "ex_schedule_no_course_overlap" => "schedule_course_overlap",
            "ex_schedule_no_teacher_overlap" => "schedule_teacher_overlap",
            "ex_schedule_no_classroom_overlap" => "schedule_classroom_overlap",
            _ => "schedule_conflict",
        };
        let message = match code {
            "schedule_course_overlap" => {
                "Another schedule slot overlaps with this one for the same course."
            }
            "schedule_teacher_overlap" => "The teacher has another overlapping schedule slot.",
            "schedule_classroom_overlap" => {
                "The classroom is already booked for an overlapping slot."
            }
            _ => "Schedule conflict.",
        };
        return AppError::Conflict {
            code,
            message: message.into(),
        };
    }
    if is_unique_violation(e.db_ref()) {
        return AppError::Conflict {
            code: "schedule_conflict",
            message: "Schedule conflict.".into(),
        };
    }
    e
}

fn to_schedule_slot_response(
    m: &schedule_slots::Model,
    sy: Option<&school_years::Model>,
    term: Option<&academic_terms::Model>,
    c: Option<&courses::Model>,
    cs: Option<&course_subjects::Model>,
    ta: Option<&teacher_assignments::Model>,
    cl: Option<&classrooms::Model>,
) -> ScheduleSlotResponse {
    ScheduleSlotResponse {
        id: m.id,
        school_year_id: m.school_year_id,
        term_id: m.term_id,
        course_id: m.course_id,
        course_subject_id: m.course_subject_id,
        teacher_assignment_id: m.teacher_assignment_id,
        classroom_id: m.classroom_id,
        day_of_week: m.day_of_week,
        starts_at: m.starts_at,
        ends_at: m.ends_at,
        created_at: m.created_at,
        updated_at: m.updated_at,
        school_year: sy.map(|s| SchoolYearSlotSummary {
            id: s.id,
            code: s.code.clone(),
            name: s.name.clone(),
        }),
        term: term.map(|t| TermSlotSummary {
            id: t.id,
            term_number: t.term_number,
            name: t.name.clone(),
        }),
        course: c.map(|co| CourseSlotSummary {
            id: co.id,
            section: co.section.clone(),
            school_year_id: co.school_year_id,
            academic_level_id: co.academic_level_id,
        }),
        course_subject: cs.map(|x| CourseSubjectSlotSummary {
            id: x.id,
            course_id: x.course_id,
            subject_id: x.subject_id,
        }),
        teacher_assignment: ta.map(|t| TeacherAssignmentSlotSummary {
            id: t.id,
            course_subject_id: t.course_subject_id,
            employee_id: t.employee_id,
            role: teacher_role_to_str(t.role.clone()),
            status: teacher_status_to_str(t.status.clone()),
        }),
        classroom: cl.map(|cr| ClassroomSlotSummary {
            id: cr.id,
            code: cr.code.clone(),
            name: cr.name.clone(),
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
