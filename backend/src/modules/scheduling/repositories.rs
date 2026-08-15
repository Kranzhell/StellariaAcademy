use chrono::{DateTime, Utc};
use sea_orm::sea_query::{Expr, IntoCondition, Value};
use sea_orm::{
    ActiveModelTrait, ColumnTrait, ConnectionTrait, EntityTrait, QueryFilter, QueryOrder,
    QuerySelect, Set,
};
use uuid::Uuid;

use crate::core::errors::AppError;
use crate::entities::{
    academic_terms, classrooms, course_subjects, courses, schedule_slots, school_years,
    teacher_assignments,
};

// ── Classrooms ──────────────────────────────────────────────────────────

pub async fn insert_classroom<C: ConnectionTrait>(
    db: &C,
    model: classrooms::ActiveModel,
) -> Result<classrooms::Model, AppError> {
    Ok(model.insert(db).await?)
}

pub async fn find_classroom_by_id<C: ConnectionTrait>(
    db: &C,
    id: Uuid,
) -> Result<Option<classrooms::Model>, AppError> {
    Ok(classrooms::Entity::find_by_id(id)
        .filter(classrooms::Column::DeletedAt.is_null())
        .one(db)
        .await?)
}

pub async fn list_classrooms_paginated<C: ConnectionTrait>(
    db: &C,
    cursor: Option<(DateTime<Utc>, Uuid)>,
    fetch_limit: u64,
) -> Result<Vec<classrooms::Model>, AppError> {
    let mut condition = classrooms::Column::DeletedAt.is_null().into_condition();

    if let Some((ts, id)) = cursor {
        let filter = Expr::cust_with_values(
            "(classrooms.created_at, classrooms.id) < ($1::timestamptz, $2::uuid)",
            vec![Value::from(ts.naive_utc()), Value::from(id)],
        )
        .into_condition();
        condition = condition.add(filter);
    }

    let rows = classrooms::Entity::find()
        .filter(condition)
        .order_by_desc(classrooms::Column::CreatedAt)
        .order_by_desc(classrooms::Column::Id)
        .limit(fetch_limit)
        .all(db)
        .await?;

    Ok(rows)
}

pub async fn soft_delete_classroom<C: ConnectionTrait>(
    db: &C,
    id: Uuid,
    now: sea_orm::entity::prelude::DateTimeWithTimeZone,
) -> Result<bool, AppError> {
    let result = classrooms::Entity::update_many()
        .col_expr(classrooms::Column::DeletedAt, Expr::value(Some(now)))
        .filter(classrooms::Column::Id.eq(id))
        .filter(classrooms::Column::DeletedAt.is_null())
        .exec(db)
        .await?;
    Ok(result.rows_affected > 0)
}

/// Aplica PATCH parcial sobre un classroom activo. `name` y `capacity`
/// pueden ser `Some(None)` para borrar explícitamente.
#[allow(clippy::too_many_arguments)]
pub async fn patch_classroom<C: ConnectionTrait>(
    db: &C,
    id: Uuid,
    code: Option<String>,
    name: Option<Option<String>>,
    capacity: Option<Option<i32>>,
    now: sea_orm::entity::prelude::DateTimeWithTimeZone,
) -> Result<bool, AppError> {
    let mut am = classrooms::ActiveModel {
        id: Set(id),
        updated_at: Set(now),
        ..Default::default()
    };
    if let Some(c) = code {
        am.code = Set(c);
    }
    if let Some(n) = name {
        am.name = Set(n);
    }
    if let Some(cap) = capacity {
        am.capacity = Set(cap);
    }
    let result = classrooms::Entity::update_many()
        .set(am)
        .filter(classrooms::Column::Id.eq(id))
        .filter(classrooms::Column::DeletedAt.is_null())
        .exec(db)
        .await?;
    Ok(result.rows_affected > 0)
}

// ── Schedule slots ─────────────────────────────────────────────────────

pub async fn insert_schedule_slot<C: ConnectionTrait>(
    db: &C,
    model: schedule_slots::ActiveModel,
) -> Result<schedule_slots::Model, AppError> {
    Ok(model.insert(db).await?)
}

pub async fn find_schedule_slot_by_id<C: ConnectionTrait>(
    db: &C,
    id: Uuid,
) -> Result<Option<schedule_slots::Model>, AppError> {
    Ok(schedule_slots::Entity::find_by_id(id)
        .filter(schedule_slots::Column::DeletedAt.is_null())
        .one(db)
        .await?)
}

pub async fn find_term_belonging_to_school_year<C: ConnectionTrait>(
    db: &C,
    term_id: Uuid,
    school_year_id: Uuid,
) -> Result<Option<academic_terms::Model>, AppError> {
    Ok(academic_terms::Entity::find_by_id(term_id)
        .filter(academic_terms::Column::SchoolYearId.eq(school_year_id))
        .one(db)
        .await?)
}

pub async fn find_school_year_active<C: ConnectionTrait>(
    db: &C,
    id: Uuid,
) -> Result<Option<school_years::Model>, AppError> {
    Ok(school_years::Entity::find_by_id(id)
        .filter(school_years::Column::IsArchived.eq(false))
        .one(db)
        .await?)
}

pub async fn find_course_with_school_year<C: ConnectionTrait>(
    db: &C,
    course_id: Uuid,
    school_year_id: Uuid,
) -> Result<Option<crate::entities::courses::Model>, AppError> {
    Ok(crate::entities::courses::Entity::find_by_id(course_id)
        .filter(crate::entities::courses::Column::SchoolYearId.eq(school_year_id))
        .filter(crate::entities::courses::Column::DeletedAt.is_null())
        .one(db)
        .await?)
}

pub async fn find_course_subject_in_course<C: ConnectionTrait>(
    db: &C,
    course_subject_id: Uuid,
    course_id: Uuid,
) -> Result<Option<course_subjects::Model>, AppError> {
    Ok(course_subjects::Entity::find_by_id(course_subject_id)
        .filter(course_subjects::Column::CourseId.eq(course_id))
        .filter(course_subjects::Column::DeletedAt.is_null())
        .one(db)
        .await?)
}

pub async fn find_teacher_assignment_consistent<C: ConnectionTrait>(
    db: &C,
    teacher_assignment_id: Uuid,
    employee_id: Uuid,
    course_subject_id: Uuid,
) -> Result<Option<teacher_assignments::Model>, AppError> {
    Ok(
        teacher_assignments::Entity::find_by_id(teacher_assignment_id)
            .filter(teacher_assignments::Column::EmployeeId.eq(employee_id))
            .filter(teacher_assignments::Column::CourseSubjectId.eq(course_subject_id))
            .filter(teacher_assignments::Column::DeletedAt.is_null())
            .one(db)
            .await?,
    )
}

pub async fn find_course_by_id<C: ConnectionTrait>(
    db: &C,
    id: Uuid,
) -> Result<Option<crate::entities::courses::Model>, AppError> {
    Ok(crate::entities::courses::Entity::find_by_id(id)
        .filter(crate::entities::courses::Column::DeletedAt.is_null())
        .one(db)
        .await?)
}

pub async fn find_course_subject<C: ConnectionTrait>(
    db: &C,
    id: Uuid,
) -> Result<Option<course_subjects::Model>, AppError> {
    Ok(course_subjects::Entity::find_by_id(id)
        .filter(course_subjects::Column::DeletedAt.is_null())
        .one(db)
        .await?)
}

pub async fn find_teacher_assignment<C: ConnectionTrait>(
    db: &C,
    id: Uuid,
) -> Result<Option<teacher_assignments::Model>, AppError> {
    Ok(teacher_assignments::Entity::find_by_id(id)
        .filter(teacher_assignments::Column::DeletedAt.is_null())
        .one(db)
        .await?)
}

#[allow(clippy::too_many_arguments)]
pub async fn list_schedule_slots_paginated<C: ConnectionTrait>(
    db: &C,
    cursor: Option<(DateTime<Utc>, Uuid)>,
    fetch_limit: u64,
    school_year_id: Option<Uuid>,
    term_id: Option<Uuid>,
    course_id: Option<Uuid>,
    teacher_employee_id: Option<Uuid>,
    classroom_id: Option<Uuid>,
    day_of_week: Option<i16>,
    scope_course_subject_ids: Option<&[Uuid]>,
) -> Result<Vec<schedule_slots::Model>, AppError> {
    let mut condition = schedule_slots::Column::DeletedAt.is_null().into_condition();

    if let Some((ts, id)) = cursor {
        let filter = Expr::cust_with_values(
            "(schedule_slots.created_at, schedule_slots.id) < ($1::timestamptz, $2::uuid)",
            vec![Value::from(ts.naive_utc()), Value::from(id)],
        )
        .into_condition();
        condition = condition.add(filter);
    }
    if let Some(sy) = school_year_id {
        condition = condition.add(schedule_slots::Column::SchoolYearId.eq(sy));
    }
    if let Some(t) = term_id {
        condition = condition.add(schedule_slots::Column::TermId.eq(t));
    }
    if let Some(c) = course_id {
        condition = condition.add(schedule_slots::Column::CourseId.eq(c));
    }
    if let Some(te) = teacher_employee_id {
        condition = condition.add(schedule_slots::Column::TeacherEmployeeId.eq(te));
    }
    if let Some(cl) = classroom_id {
        condition = condition.add(schedule_slots::Column::ClassroomId.eq(cl));
    }
    if let Some(d) = day_of_week {
        condition = condition.add(schedule_slots::Column::DayOfWeek.eq(d));
    }
    if let Some(ids) = scope_course_subject_ids {
        if ids.is_empty() {
            return Ok(Vec::new());
        }
        condition =
            condition.add(schedule_slots::Column::CourseSubjectId.is_in(ids.iter().copied()));
    }

    let rows = schedule_slots::Entity::find()
        .filter(condition)
        .order_by_desc(schedule_slots::Column::CreatedAt)
        .order_by_desc(schedule_slots::Column::Id)
        .limit(fetch_limit)
        .all(db)
        .await?;

    Ok(rows)
}

pub async fn list_school_years_by_ids<C: ConnectionTrait>(
    db: &C,
    ids: Vec<Uuid>,
) -> Result<Vec<school_years::Model>, AppError> {
    if ids.is_empty() {
        return Ok(Vec::new());
    }
    Ok(school_years::Entity::find()
        .filter(school_years::Column::Id.is_in(ids))
        .all(db)
        .await?)
}

pub async fn list_terms_by_ids<C: ConnectionTrait>(
    db: &C,
    ids: Vec<Uuid>,
) -> Result<Vec<academic_terms::Model>, AppError> {
    if ids.is_empty() {
        return Ok(Vec::new());
    }
    Ok(academic_terms::Entity::find()
        .filter(academic_terms::Column::Id.is_in(ids))
        .all(db)
        .await?)
}

pub async fn list_courses_by_ids<C: ConnectionTrait>(
    db: &C,
    ids: Vec<Uuid>,
) -> Result<Vec<courses::Model>, AppError> {
    if ids.is_empty() {
        return Ok(Vec::new());
    }
    Ok(courses::Entity::find()
        .filter(courses::Column::Id.is_in(ids))
        .filter(courses::Column::DeletedAt.is_null())
        .all(db)
        .await?)
}

pub async fn list_course_subjects_by_ids<C: ConnectionTrait>(
    db: &C,
    ids: Vec<Uuid>,
) -> Result<Vec<course_subjects::Model>, AppError> {
    if ids.is_empty() {
        return Ok(Vec::new());
    }
    Ok(course_subjects::Entity::find()
        .filter(course_subjects::Column::Id.is_in(ids))
        .filter(course_subjects::Column::DeletedAt.is_null())
        .all(db)
        .await?)
}

pub async fn list_teacher_assignments_by_ids<C: ConnectionTrait>(
    db: &C,
    ids: Vec<Uuid>,
) -> Result<Vec<teacher_assignments::Model>, AppError> {
    if ids.is_empty() {
        return Ok(Vec::new());
    }
    Ok(teacher_assignments::Entity::find()
        .filter(teacher_assignments::Column::Id.is_in(ids))
        .filter(teacher_assignments::Column::DeletedAt.is_null())
        .all(db)
        .await?)
}

pub async fn list_classrooms_by_ids<C: ConnectionTrait>(
    db: &C,
    ids: Vec<Uuid>,
) -> Result<Vec<classrooms::Model>, AppError> {
    if ids.is_empty() {
        return Ok(Vec::new());
    }
    Ok(classrooms::Entity::find()
        .filter(classrooms::Column::Id.is_in(ids))
        .filter(classrooms::Column::DeletedAt.is_null())
        .all(db)
        .await?)
}

pub async fn soft_delete_schedule_slot<C: ConnectionTrait>(
    db: &C,
    id: Uuid,
    now: sea_orm::entity::prelude::DateTimeWithTimeZone,
) -> Result<bool, AppError> {
    let result = schedule_slots::Entity::update_many()
        .col_expr(schedule_slots::Column::DeletedAt, Expr::value(Some(now)))
        .filter(schedule_slots::Column::Id.eq(id))
        .filter(schedule_slots::Column::DeletedAt.is_null())
        .exec(db)
        .await?;
    Ok(result.rows_affected > 0)
}

/// Aplica PATCH parcial sobre un schedule_slot activo. `term_id` y
/// `classroom_id` admiten `Some(None)` para desvincular explícitamente.
/// Cambiar time/course/teacher revalida las EXCLUDE GIST del esquema
/// (la traducción se hace en services.translate_schedule_slot_db_err).
#[allow(clippy::too_many_arguments)]
pub async fn patch_schedule_slot<C: ConnectionTrait>(
    db: &C,
    id: Uuid,
    term_id: Option<Option<Uuid>>,
    classroom_id: Option<Option<Uuid>>,
    day_of_week: Option<i16>,
    starts_at: Option<chrono::NaiveTime>,
    ends_at: Option<chrono::NaiveTime>,
    now: sea_orm::entity::prelude::DateTimeWithTimeZone,
) -> Result<bool, AppError> {
    let mut am = schedule_slots::ActiveModel {
        id: Set(id),
        updated_at: Set(now),
        ..Default::default()
    };
    if let Some(t) = term_id {
        am.term_id = Set(t);
    }
    if let Some(c) = classroom_id {
        am.classroom_id = Set(c);
    }
    if let Some(d) = day_of_week {
        am.day_of_week = Set(d);
    }
    if let Some(s) = starts_at {
        am.starts_at = Set(s);
    }
    if let Some(e) = ends_at {
        am.ends_at = Set(e);
    }
    let result = schedule_slots::Entity::update_many()
        .set(am)
        .filter(schedule_slots::Column::Id.eq(id))
        .filter(schedule_slots::Column::DeletedAt.is_null())
        .exec(db)
        .await?;
    Ok(result.rows_affected > 0)
}
