
use std::collections::HashMap;

use loco_rs::prelude::*;
use sea_orm::{
    ActiveModelTrait, ActiveValue, DatabaseTransaction, DbErr, EntityTrait, QueryFilter,
    QuerySelect, entity::prelude::DateTimeWithTimeZone,
};
use uuid::Uuid;

use crate::{
    errors,
    models::{
        _entities::sea_orm_active_enums::EnrollmentStatus,
        courses,
        enrollments::{ActiveModel, Model},
        students,
    },
    services::{
        audit::{self, AuditActor, AuditEvent, action},
        directory::unique_violation_constraint,
        enrollments::{
            CourseLookup, PersonLookup, begin_txn, ensure_course_visible, ensure_year_open,
            load_course_any, load_course_summary, load_course_with_level, load_student_summary,
        },
    },
    views::{
        common::Page,
        enrollments::{
            CreateEnrollmentRequest, EnrollmentResponse, EnrollmentStudentSummary,
            ListEnrollmentsQuery, UpdateEnrollmentRequest, enrollment_status_to_str,
            parse_enrollment_status,
        },
    },
};

pub async fn create(ctx: &AppContext, req: &CreateEnrollmentRequest) -> Result<EnrollmentResponse> {
    let student = students::Model::find_active_by_id(&ctx.db, req.student_id).await?;
    let (course, _level) = load_course_with_level(&ctx.db, req.course_id).await?;
    if let Some(school_year_id) = req.school_year_id
        && school_year_id != course.school_year_id
    {
        return Err(errors::validation_error(
            "school_year_id does not match the course",
        ));
    }
    ensure_year_open(&ctx.db, course.school_year_id).await?;

    let now: DateTimeWithTimeZone = chrono::Utc::now().into();
    let today = chrono::Local::now().date_naive();
    let txn = begin_txn(ctx).await?;
    let created =
        create_in_txn(&txn, student.id, course.id, req.enrollment_date, now, today).await?;
    txn.commit().await?;

    Ok(EnrollmentResponse::from_parts(
        &created.model,
        Some(load_student_summary(&ctx.db, &student).await?),
        Some(load_course_summary(&ctx.db, &created.course).await?),
    ))
}

pub(crate) struct CreatedEnrollment {
    pub model: Model,
    pub course: courses::Model,
}

pub(crate) async fn create_in_txn(
    txn: &DatabaseTransaction,
    student_id: Uuid,
    course_id: Uuid,
    enrollment_date: Option<chrono::NaiveDate>,
    now: DateTimeWithTimeZone,
    today: chrono::NaiveDate,
) -> Result<CreatedEnrollment> {
    let student = students::Model::find_active_by_id(txn, student_id).await?;
    let (course, _level) = load_course_with_level(txn, course_id).await?;
    ensure_year_open(txn, course.school_year_id).await?;

    courses::Entity::find_by_id(course.id)
        .lock_exclusive()
        .one(txn)
        .await?;

    if Model::find_current_for_student_in_year(txn, student.id, course.school_year_id, None)
        .await?
        .is_some()
    {
        return Err(student_already_enrolled_in_year());
    }
    if Model::find_active_for_student_in_course(txn, student.id, course.id, None)
        .await?
        .is_some()
    {
        return Err(errors::business_conflict(
            "student_already_enrolled_in_course",
            "The student already has an active enrollment in this course",
        ));
    }
    let active = Model::count_active_in_course(txn, course.id).await?;
    if active >= u64::try_from(course.max_capacity).unwrap_or(0) {
        return Err(errors::business_conflict(
            "course_capacity_exceeded",
            "The course has reached its maximum capacity",
        ));
    }

    let model = ActiveModel {
        id: ActiveValue::Set(Uuid::new_v4()),
        student_id: ActiveValue::Set(student.id),
        school_year_id: ActiveValue::Set(course.school_year_id),
        course_id: ActiveValue::Set(course.id),
        status: ActiveValue::Set(EnrollmentStatus::Active),
        enrollment_date: ActiveValue::Set(enrollment_date.unwrap_or(today)),
        withdrawal_date: ActiveValue::Set(None),
        created_at: ActiveValue::Set(now),
        updated_at: ActiveValue::Set(now),
        deleted_at: ActiveValue::Set(None),
    }
    .insert(txn)
    .await
    .map_err(map_enrollment_unique)?;

    Ok(CreatedEnrollment { model, course })
}

pub async fn list(
    ctx: &AppContext,
    query: &ListEnrollmentsQuery,
    visible_course_ids: Option<&[Uuid]>,
) -> Result<Page<EnrollmentResponse>> {
    let status = query
        .status
        .as_deref()
        .map(parse_enrollment_status)
        .transpose()
        .map_err(errors::validation_error)?;
    let page = Model::paginate_live(
        &ctx.db,
        &query.pagination,
        query.student_id,
        query.school_year_id,
        query.course_id,
        status,
        query.q.as_deref(),
        visible_course_ids,
    )
    .await?;

    let student_ids: Vec<Uuid> = page.page.iter().map(|row| row.student_id).collect();
    let students = students::Entity::find()
        .filter(students::Column::Id.is_in(student_ids))
        .all(&ctx.db)
        .await?;
    let student_map: HashMap<Uuid, students::Model> =
        students.iter().map(|row| (row.id, row.clone())).collect();
    let person_lookup =
        PersonLookup::load(&ctx.db, students.iter().map(|student| student.person_id)).await?;
    let course_lookup =
        CourseLookup::load(&ctx.db, page.page.iter().map(|row| row.course_id)).await?;

    Ok(Page::map(page, |row| {
        let student = student_map.get(&row.student_id).map(|student| {
            EnrollmentStudentSummary::from_parts(student, person_lookup.get(student.person_id))
        });
        EnrollmentResponse::from_parts(&row, student, course_lookup.summary(row.course_id))
    }))
}

pub async fn get(
    ctx: &AppContext,
    id: Uuid,
    visible: Option<&[Uuid]>,
) -> Result<EnrollmentResponse> {
    let model = Model::find_live_by_id(&ctx.db, id).await?;
    ensure_course_visible(model.course_id, visible)?;
    let student = students::Entity::find_by_id(model.student_id)
        .one(&ctx.db)
        .await?;
    let course = courses::Entity::find_by_id(model.course_id)
        .one(&ctx.db)
        .await?;
    let student_summary = match student.as_ref() {
        Some(student) => Some(load_student_summary(&ctx.db, student).await?),
        None => None,
    };
    let course_summary = match course.as_ref() {
        Some(course) => Some(load_course_summary(&ctx.db, course).await?),
        None => None,
    };
    Ok(EnrollmentResponse::from_parts(
        &model,
        student_summary,
        course_summary,
    ))
}

pub async fn update(
    ctx: &AppContext,
    id: Uuid,
    req: &UpdateEnrollmentRequest,
    actor: &AuditActor,
) -> Result<EnrollmentResponse> {
    let enrollment = Model::find_live_by_id(&ctx.db, id).await?;
    let course = load_course_any(&ctx.db, enrollment.course_id).await?;
    ensure_year_open(&ctx.db, course.school_year_id).await?;

    let new_status = match req.status.as_deref() {
        Some(raw) => parse_enrollment_status(raw).map_err(errors::validation_error)?,
        None => enrollment.status,
    };
    let status_changed = new_status != enrollment.status;
    if status_changed {
        if is_terminal_status(enrollment.status) {
            return Err(errors::business_conflict(
                "enrollment_invalid_status_transition",
                "Cannot transition from a terminal enrollment status",
            ));
        }
        if matches!(
            new_status,
            EnrollmentStatus::Active | EnrollmentStatus::Promoted
        ) && Model::find_current_for_student_in_year(
            &ctx.db,
            enrollment.student_id,
            enrollment.school_year_id,
            Some(enrollment.id),
        )
        .await?
        .is_some()
        {
            return Err(student_already_enrolled_in_year());
        }
    }

    let today = chrono::Local::now().date_naive();
    let withdrawal_date = if new_status == EnrollmentStatus::Withdrawn {
        req.withdrawal_date
            .or(enrollment.withdrawal_date)
            .or(Some(today))
    } else {
        req.withdrawal_date.or(enrollment.withdrawal_date)
    };
    if let Some(withdrawal_date) = withdrawal_date
        && withdrawal_date < enrollment.enrollment_date
    {
        return Err(errors::validation_error(
            "withdrawal_date must be greater than or equal to enrollment_date",
        ));
    }

    let student = students::Entity::find_by_id(enrollment.student_id)
        .one(&ctx.db)
        .await?;
    let previous_status = enrollment.status;
    let mut active: ActiveModel = enrollment.into();
    active.status = ActiveValue::Set(new_status);
    active.withdrawal_date = ActiveValue::Set(withdrawal_date);

    let txn = begin_txn(ctx).await?;
    let updated = active.update(&txn).await.map_err(map_enrollment_unique)?;
    let event = AuditEvent::new("enrollments", id, action::ENROLLMENT_STATUS_CHANGED)
        .before(serde_json::json!({
            "status": enrollment_status_to_str(previous_status),
        }))
        .after(serde_json::json!({
            "status": enrollment_status_to_str(new_status),
            "withdrawal_date": withdrawal_date,
            "reason": req.reason,
        }));
    let event = match req.reason.as_deref() {
        Some(reason) => event.reason(reason),
        None => event,
    };
    audit::record(&txn, actor, &event).await?;
    txn.commit().await?;
    let student_summary = match student.as_ref() {
        Some(student) => Some(load_student_summary(&ctx.db, student).await?),
        None => None,
    };
    Ok(EnrollmentResponse::from_parts(
        &updated,
        student_summary,
        Some(load_course_summary(&ctx.db, &course).await?),
    ))
}

pub async fn delete(ctx: &AppContext, id: Uuid) -> Result<()> {
    let enrollment = Model::find_live_by_id(&ctx.db, id).await?;
    let course = load_course_any(&ctx.db, enrollment.course_id).await?;
    ensure_year_open(&ctx.db, course.school_year_id).await?;

    let mut active: ActiveModel = enrollment.into();
    active.deleted_at = ActiveValue::Set(Some(chrono::Utc::now().into()));
    active.update(&ctx.db).await?;
    Ok(())
}

fn is_terminal_status(status: EnrollmentStatus) -> bool {
    matches!(
        status,
        EnrollmentStatus::Withdrawn
            | EnrollmentStatus::Transferred
            | EnrollmentStatus::Graduated
            | EnrollmentStatus::Cancelled
    )
}

fn student_already_enrolled_in_year() -> Error {
    errors::business_conflict(
        "student_already_enrolled_in_year",
        "The student already has an active enrollment for this school year",
    )
}

fn map_enrollment_unique(err: DbErr) -> Error {
    match unique_violation_constraint(&err) {
        Some("ux_enrollments_one_current_per_student_year") => student_already_enrolled_in_year(),
        Some("ux_enrollments_student_course_active") => errors::business_conflict(
            "student_already_enrolled_in_course",
            "The student already has an active enrollment in this course",
        ),
        _ => err.into(),
    }
}
