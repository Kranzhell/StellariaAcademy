use chrono::{DateTime, Utc};
use sea_orm::prelude::Decimal;
use sea_orm::sea_query::{Expr, IntoCondition, Value};
use sea_orm::{
    ActiveModelTrait, ColumnTrait, ConnectionTrait, EntityTrait, QueryFilter, QueryOrder,
    QuerySelect, Set,
};
use uuid::Uuid;

use crate::core::errors::AppError;
use crate::entities::{
    academic_levels, course_subjects, courses, employees, enrollments, school_years, students,
    subjects, teacher_assignments,
};
use crate::entities::sea_orm_active_enums::{
    GradingScaleType, TeacherAssignmentRole, TeacherAssignmentStatus,
};

// ── Subjects ───────────────────────────────────────────────────────────

pub async fn insert_subject<C: ConnectionTrait>(
    db: &C,
    model: subjects::ActiveModel,
) -> Result<subjects::Model, AppError> {
    Ok(model.insert(db).await?)
}

pub async fn find_subject_by_id<C: ConnectionTrait>(
    db: &C,
    id: Uuid,
) -> Result<Option<subjects::Model>, AppError> {
    Ok(subjects::Entity::find_by_id(id)
        .filter(subjects::Column::DeletedAt.is_null())
        .one(db)
        .await?)
}

/// Lista subjects activos usando paginación cursor-based. El caller debe
/// solicitar `limit + 1` elementos para que [`crate::core::pagination::build_page`]
/// pueda detectar si hay una página siguiente.
pub async fn list_subjects_paginated<C: ConnectionTrait>(
    db: &C,
    cursor: Option<(DateTime<Utc>, Uuid)>,
    fetch_limit: u64,
    is_specialty: Option<bool>,
) -> Result<Vec<subjects::Model>, AppError> {
    let mut condition = subjects::Column::DeletedAt.is_null().into_condition();

    if let Some((ts, id)) = cursor {
        let filter = Expr::cust_with_values(
            "(subjects.created_at, subjects.id) < ($1::timestamptz, $2::uuid)",
            vec![Value::from(ts.naive_utc()), Value::from(id)],
        )
        .into_condition();
        condition = condition.add(filter);
    }

    if let Some(specialty) = is_specialty {
        condition = condition.add(subjects::Column::IsSpecialty.eq(specialty));
    }

    let rows = subjects::Entity::find()
        .filter(condition)
        .order_by_desc(subjects::Column::CreatedAt)
        .order_by_desc(subjects::Column::Id)
        .limit(fetch_limit)
        .all(db)
        .await?;

    Ok(rows)
}

pub async fn soft_delete_subject<C: ConnectionTrait>(
    db: &C,
    id: Uuid,
    now: sea_orm::entity::prelude::DateTimeWithTimeZone,
) -> Result<bool, AppError> {
    let result = subjects::Entity::update_many()
        .col_expr(subjects::Column::DeletedAt, Expr::value(Some(now)))
        .filter(subjects::Column::Id.eq(id))
        .filter(subjects::Column::DeletedAt.is_null())
        .exec(db)
        .await?;
    Ok(result.rows_affected > 0)
}

/// Aplica PATCH parcial sobre un subject activo. Los argumentos `None`
/// conservan el valor actual; `Some(Some(x))` actualiza; `Some(None)`
/// en `code` borra el código explícitamente.
#[allow(clippy::too_many_arguments)]
pub async fn patch_subject<C: ConnectionTrait>(
    db: &C,
    id: Uuid,
    code: Option<Option<String>>,
    name: Option<String>,
    is_specialty: Option<bool>,
    report_card_order: Option<i32>,
    default_grading_scale: Option<GradingScaleType>,
    now: sea_orm::entity::prelude::DateTimeWithTimeZone,
) -> Result<bool, AppError> {
    let mut am = subjects::ActiveModel {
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
    if let Some(s) = is_specialty {
        am.is_specialty = Set(s);
    }
    if let Some(o) = report_card_order {
        am.report_card_order = Set(Some(o));
    }
    if let Some(s) = default_grading_scale {
        am.default_grading_scale = Set(s);
    }
    let result = subjects::Entity::update_many()
        .set(am)
        .filter(subjects::Column::Id.eq(id))
        .filter(subjects::Column::DeletedAt.is_null())
        .exec(db)
        .await?;
    Ok(result.rows_affected > 0)
}

// ── Courses ────────────────────────────────────────────────────────────

pub async fn insert_course<C: ConnectionTrait>(
    db: &C,
    model: courses::ActiveModel,
) -> Result<courses::Model, AppError> {
    Ok(model.insert(db).await?)
}

pub async fn find_course_by_id<C: ConnectionTrait>(
    db: &C,
    id: Uuid,
) -> Result<Option<courses::Model>, AppError> {
    Ok(courses::Entity::find_by_id(id)
        .filter(courses::Column::DeletedAt.is_null())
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

pub async fn find_academic_level<C: ConnectionTrait>(
    db: &C,
    id: Uuid,
) -> Result<Option<academic_levels::Model>, AppError> {
    Ok(academic_levels::Entity::find_by_id(id).one(db).await?)
}

pub async fn find_employee_active<C: ConnectionTrait>(
    db: &C,
    id: Uuid,
) -> Result<Option<employees::Model>, AppError> {
    Ok(employees::Entity::find_by_id(id)
        .filter(employees::Column::DeletedAt.is_null())
        .one(db)
        .await?)
}

pub async fn list_courses_paginated<C: ConnectionTrait>(
    db: &C,
    cursor: Option<(DateTime<Utc>, Uuid)>,
    fetch_limit: u64,
    school_year_id: Option<Uuid>,
    academic_level_id: Option<Uuid>,
    homeroom_teacher_id: Option<Uuid>,
) -> Result<Vec<courses::Model>, AppError> {
    let mut condition = courses::Column::DeletedAt.is_null().into_condition();

    if let Some((ts, id)) = cursor {
        let filter = Expr::cust_with_values(
            "(courses.created_at, courses.id) < ($1::timestamptz, $2::uuid)",
            vec![Value::from(ts.naive_utc()), Value::from(id)],
        )
        .into_condition();
        condition = condition.add(filter);
    }

    if let Some(sy) = school_year_id {
        condition = condition.add(courses::Column::SchoolYearId.eq(sy));
    }
    if let Some(al) = academic_level_id {
        condition = condition.add(courses::Column::AcademicLevelId.eq(al));
    }
    if let Some(ht) = homeroom_teacher_id {
        condition = condition.add(courses::Column::HomeroomTeacherId.eq(ht));
    }

    let rows = courses::Entity::find()
        .filter(condition)
        .order_by_desc(courses::Column::CreatedAt)
        .order_by_desc(courses::Column::Id)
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

pub async fn list_academic_levels_by_ids<C: ConnectionTrait>(
    db: &C,
    ids: Vec<Uuid>,
) -> Result<Vec<academic_levels::Model>, AppError> {
    if ids.is_empty() {
        return Ok(Vec::new());
    }
    Ok(academic_levels::Entity::find()
        .filter(academic_levels::Column::Id.is_in(ids))
        .all(db)
        .await?)
}

pub async fn soft_delete_course<C: ConnectionTrait>(
    db: &C,
    id: Uuid,
    now: sea_orm::entity::prelude::DateTimeWithTimeZone,
) -> Result<bool, AppError> {
    let result = courses::Entity::update_many()
        .col_expr(courses::Column::DeletedAt, Expr::value(Some(now)))
        .filter(courses::Column::Id.eq(id))
        .filter(courses::Column::DeletedAt.is_null())
        .exec(db)
        .await?;
    Ok(result.rows_affected > 0)
}

/// PATCH parcial: actualiza solo los campos provistos. Devuelve
/// `true` si la fila se actualizó, `false` si no existe.
pub async fn patch_course<C: ConnectionTrait>(
    db: &C,
    id: Uuid,
    section: Option<String>,
    homeroom_teacher_id: Option<Option<Uuid>>,
    max_capacity: Option<i32>,
    now: sea_orm::entity::prelude::DateTimeWithTimeZone,
) -> Result<bool, AppError> {
    let mut update = courses::Entity::update_many()
        .col_expr(courses::Column::UpdatedAt, Expr::value(now))
        .filter(courses::Column::Id.eq(id))
        .filter(courses::Column::DeletedAt.is_null());

    if let Some(s) = section {
        update = update.col_expr(courses::Column::Section, Expr::value(s));
    }
    if let Some(h) = homeroom_teacher_id {
        update = update.col_expr(courses::Column::HomeroomTeacherId, Expr::value(h));
    }
    if let Some(c) = max_capacity {
        update = update.col_expr(courses::Column::MaxCapacity, Expr::value(c));
    }

    let result = update.exec(db).await?;
    Ok(result.rows_affected > 0)
}

// ── Course subjects ────────────────────────────────────────────────────

pub async fn insert_course_subject<C: ConnectionTrait>(
    db: &C,
    model: crate::entities::course_subjects::ActiveModel,
) -> Result<crate::entities::course_subjects::Model, AppError> {
    use sea_orm::ActiveModelTrait;
    Ok(model.insert(db).await?)
}

pub async fn find_course_subject<C: ConnectionTrait>(
    db: &C,
    id: Uuid,
) -> Result<Option<crate::entities::course_subjects::Model>, AppError> {
    use crate::entities::course_subjects;
    Ok(course_subjects::Entity::find_by_id(id)
        .filter(course_subjects::Column::DeletedAt.is_null())
        .one(db)
        .await?)
}

pub async fn find_course_subject_by_pair<C: ConnectionTrait>(
    db: &C,
    course_id: Uuid,
    subject_id: Uuid,
) -> Result<Option<crate::entities::course_subjects::Model>, AppError> {
    use crate::entities::course_subjects;
    Ok(course_subjects::Entity::find()
        .filter(course_subjects::Column::CourseId.eq(course_id))
        .filter(course_subjects::Column::SubjectId.eq(subject_id))
        .filter(course_subjects::Column::DeletedAt.is_null())
        .one(db)
        .await?)
}

pub async fn list_course_subjects_paginated<C: ConnectionTrait>(
    db: &C,
    course_id: Uuid,
    cursor: Option<(DateTime<Utc>, Uuid)>,
    fetch_limit: u64,
) -> Result<Vec<crate::entities::course_subjects::Model>, AppError> {
    use crate::entities::course_subjects;
    let mut condition = course_subjects::Column::DeletedAt
        .is_null()
        .into_condition()
        .add(course_subjects::Column::CourseId.eq(course_id));

    if let Some((ts, id)) = cursor {
        let filter = Expr::cust_with_values(
            "(course_subjects.created_at, course_subjects.id) < ($1::timestamptz, $2::uuid)",
            vec![Value::from(ts.naive_utc()), Value::from(id)],
        )
        .into_condition();
        condition = condition.add(filter);
    }

    let rows = course_subjects::Entity::find()
        .filter(condition)
        .order_by_desc(course_subjects::Column::CreatedAt)
        .order_by_desc(course_subjects::Column::Id)
        .limit(fetch_limit)
        .all(db)
        .await?;

    Ok(rows)
}

pub async fn list_subjects_by_ids<C: ConnectionTrait>(
    db: &C,
    ids: Vec<Uuid>,
) -> Result<Vec<subjects::Model>, AppError> {
    if ids.is_empty() {
        return Ok(Vec::new());
    }
    Ok(subjects::Entity::find()
        .filter(subjects::Column::Id.is_in(ids))
        .filter(subjects::Column::DeletedAt.is_null())
        .all(db)
        .await?)
}

pub async fn soft_delete_course_subject<C: ConnectionTrait>(
    db: &C,
    id: Uuid,
    now: sea_orm::entity::prelude::DateTimeWithTimeZone,
) -> Result<bool, AppError> {
    use crate::entities::course_subjects;
    let result = course_subjects::Entity::update_many()
        .col_expr(course_subjects::Column::DeletedAt, Expr::value(Some(now)))
        .filter(course_subjects::Column::Id.eq(id))
        .filter(course_subjects::Column::DeletedAt.is_null())
        .exec(db)
        .await?;
    Ok(result.rows_affected > 0)
}

/// Aplica PATCH parcial sobre un course_subject activo (por id interno).
pub async fn patch_course_subject<C: ConnectionTrait>(
    db: &C,
    id: Uuid,
    grading_scale: Option<GradingScaleType>,
    weekly_hours: Option<i16>,
    report_card_order: Option<i32>,
    now: sea_orm::entity::prelude::DateTimeWithTimeZone,
) -> Result<bool, AppError> {
    use crate::entities::course_subjects;
    let mut am = course_subjects::ActiveModel {
        id: Set(id),
        updated_at: Set(now),
        ..Default::default()
    };
    if let Some(s) = grading_scale {
        am.grading_scale = Set(s);
    }
    if let Some(h) = weekly_hours {
        am.weekly_hours = Set(h);
    }
    if let Some(o) = report_card_order {
        am.report_card_order = Set(Some(o));
    }
    let result = course_subjects::Entity::update_many()
        .set(am)
        .filter(course_subjects::Column::Id.eq(id))
        .filter(course_subjects::Column::DeletedAt.is_null())
        .exec(db)
        .await?;
    Ok(result.rows_affected > 0)
}

// ── Teacher assignments ────────────────────────────────────────────────

pub async fn insert_teacher_assignment<C: ConnectionTrait>(
    db: &C,
    model: teacher_assignments::ActiveModel,
) -> Result<teacher_assignments::Model, AppError> {
    Ok(model.insert(db).await?)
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

pub async fn list_teacher_assignments_paginated<C: ConnectionTrait>(
    db: &C,
    cursor: Option<(DateTime<Utc>, Uuid)>,
    fetch_limit: u64,
    course_subject_id: Option<Uuid>,
    employee_id: Option<Uuid>,
) -> Result<Vec<teacher_assignments::Model>, AppError> {
    let mut condition = teacher_assignments::Column::DeletedAt
        .is_null()
        .into_condition();

    if let Some((ts, id)) = cursor {
        let filter = Expr::cust_with_values(
            "(teacher_assignments.created_at, teacher_assignments.id) < ($1::timestamptz, $2::uuid)",
            vec![Value::from(ts.naive_utc()), Value::from(id)],
        )
        .into_condition();
        condition = condition.add(filter);
    }

    if let Some(cs) = course_subject_id {
        condition = condition.add(teacher_assignments::Column::CourseSubjectId.eq(cs));
    }
    if let Some(emp) = employee_id {
        condition = condition.add(teacher_assignments::Column::EmployeeId.eq(emp));
    }

    let rows = teacher_assignments::Entity::find()
        .filter(condition)
        .order_by_desc(teacher_assignments::Column::CreatedAt)
        .order_by_desc(teacher_assignments::Column::Id)
        .limit(fetch_limit)
        .all(db)
        .await?;

    Ok(rows)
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

pub async fn list_employees_by_ids<C: ConnectionTrait>(
    db: &C,
    ids: Vec<Uuid>,
) -> Result<Vec<employees::Model>, AppError> {
    if ids.is_empty() {
        return Ok(Vec::new());
    }
    Ok(employees::Entity::find()
        .filter(employees::Column::Id.is_in(ids))
        .filter(employees::Column::DeletedAt.is_null())
        .all(db)
        .await?)
}

pub async fn soft_delete_teacher_assignment<C: ConnectionTrait>(
    db: &C,
    id: Uuid,
    now: sea_orm::entity::prelude::DateTimeWithTimeZone,
) -> Result<bool, AppError> {
    let result = teacher_assignments::Entity::update_many()
        .col_expr(
            teacher_assignments::Column::DeletedAt,
            Expr::value(Some(now)),
        )
        .filter(teacher_assignments::Column::Id.eq(id))
        .filter(teacher_assignments::Column::DeletedAt.is_null())
        .exec(db)
        .await?;
    Ok(result.rows_affected > 0)
}

/// Aplica PATCH parcial sobre un teacher_assignment activo (por id).
#[allow(clippy::too_many_arguments)]
pub async fn patch_teacher_assignment<C: ConnectionTrait>(
    db: &C,
    id: Uuid,
    role: Option<TeacherAssignmentRole>,
    status: Option<TeacherAssignmentStatus>,
    valid_from: Option<chrono::NaiveDate>,
    valid_until: Option<chrono::NaiveDate>,
    workload_percentage: Option<Decimal>,
    now: sea_orm::entity::prelude::DateTimeWithTimeZone,
) -> Result<bool, AppError> {
    let mut am = teacher_assignments::ActiveModel {
        id: Set(id),
        updated_at: Set(now),
        ..Default::default()
    };
    if let Some(r) = role {
        am.role = Set(r);
    }
    if let Some(s) = status {
        am.status = Set(s);
    }
    if let Some(d) = valid_from {
        am.valid_from = Set(Some(d));
    }
    if let Some(d) = valid_until {
        am.valid_until = Set(Some(d));
    }
    if let Some(w) = workload_percentage {
        am.workload_percentage = Set(w);
    }
    let result = teacher_assignments::Entity::update_many()
        .set(am)
        .filter(teacher_assignments::Column::Id.eq(id))
        .filter(teacher_assignments::Column::DeletedAt.is_null())
        .exec(db)
        .await?;
    Ok(result.rows_affected > 0)
}

// ── Enrollments ────────────────────────────────────────────────────────

pub async fn insert_enrollment<C: ConnectionTrait>(
    db: &C,
    model: enrollments::ActiveModel,
) -> Result<enrollments::Model, AppError> {
    Ok(model.insert(db).await?)
}

pub async fn find_enrollment_by_id<C: ConnectionTrait>(
    db: &C,
    id: Uuid,
) -> Result<Option<enrollments::Model>, AppError> {
    Ok(enrollments::Entity::find_by_id(id)
        .filter(enrollments::Column::DeletedAt.is_null())
        .one(db)
        .await?)
}

pub async fn find_student_active<C: ConnectionTrait>(
    db: &C,
    id: Uuid,
) -> Result<Option<students::Model>, AppError> {
    Ok(students::Entity::find_by_id(id)
        .filter(students::Column::DeletedAt.is_null())
        .one(db)
        .await?)
}

pub async fn find_course_with_school_year<C: ConnectionTrait>(
    db: &C,
    course_id: Uuid,
    school_year_id: Uuid,
) -> Result<Option<courses::Model>, AppError> {
    Ok(courses::Entity::find_by_id(course_id)
        .filter(courses::Column::SchoolYearId.eq(school_year_id))
        .filter(courses::Column::DeletedAt.is_null())
        .one(db)
        .await?)
}

pub async fn list_enrollments_paginated<C: ConnectionTrait>(
    db: &C,
    cursor: Option<(DateTime<Utc>, Uuid)>,
    fetch_limit: u64,
    student_id: Option<Uuid>,
    school_year_id: Option<Uuid>,
    course_id: Option<Uuid>,
    status: Option<crate::entities::sea_orm_active_enums::EnrollmentStatus>,
) -> Result<Vec<enrollments::Model>, AppError> {
    let mut condition = enrollments::Column::DeletedAt.is_null().into_condition();

    if let Some((ts, id)) = cursor {
        let filter = Expr::cust_with_values(
            "(enrollments.created_at, enrollments.id) < ($1::timestamptz, $2::uuid)",
            vec![Value::from(ts.naive_utc()), Value::from(id)],
        )
        .into_condition();
        condition = condition.add(filter);
    }
    if let Some(s) = student_id {
        condition = condition.add(enrollments::Column::StudentId.eq(s));
    }
    if let Some(sy) = school_year_id {
        condition = condition.add(enrollments::Column::SchoolYearId.eq(sy));
    }
    if let Some(c) = course_id {
        condition = condition.add(enrollments::Column::CourseId.eq(c));
    }
    if let Some(st) = status {
        condition = condition.add(enrollments::Column::Status.eq(st));
    }

    let rows = enrollments::Entity::find()
        .filter(condition)
        .order_by_desc(enrollments::Column::CreatedAt)
        .order_by_desc(enrollments::Column::Id)
        .limit(fetch_limit)
        .all(db)
        .await?;

    Ok(rows)
}

pub async fn update_enrollment_status<C: ConnectionTrait>(
    db: &C,
    id: Uuid,
    new_status: crate::entities::sea_orm_active_enums::EnrollmentStatus,
    withdrawal_date: Option<chrono::NaiveDate>,
    now: sea_orm::entity::prelude::DateTimeWithTimeZone,
) -> Result<bool, AppError> {
    let mut active = enrollments::ActiveModel {
        status: Set(new_status),
        updated_at: Set(now),
        ..Default::default()
    };
    if let Some(wd) = withdrawal_date {
        active.withdrawal_date = Set(Some(wd));
    }
    let result = enrollments::Entity::update_many()
        .set(active)
        .filter(enrollments::Column::Id.eq(id))
        .filter(enrollments::Column::DeletedAt.is_null())
        .exec(db)
        .await?;
    Ok(result.rows_affected > 0)
}

pub async fn list_students_by_ids<C: ConnectionTrait>(
    db: &C,
    ids: Vec<Uuid>,
) -> Result<Vec<students::Model>, AppError> {
    if ids.is_empty() {
        return Ok(Vec::new());
    }
    Ok(students::Entity::find()
        .filter(students::Column::Id.is_in(ids))
        .filter(students::Column::DeletedAt.is_null())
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

pub async fn soft_delete_enrollment<C: ConnectionTrait>(
    db: &C,
    id: Uuid,
    now: sea_orm::entity::prelude::DateTimeWithTimeZone,
) -> Result<bool, AppError> {
    let result = enrollments::Entity::update_many()
        .col_expr(enrollments::Column::DeletedAt, Expr::value(Some(now)))
        .filter(enrollments::Column::Id.eq(id))
        .filter(enrollments::Column::DeletedAt.is_null())
        .exec(db)
        .await?;
    Ok(result.rows_affected > 0)
}
