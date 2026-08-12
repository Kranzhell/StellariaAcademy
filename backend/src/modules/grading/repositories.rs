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
    academic_audit_logs, enrollments, evaluations, student_evaluation_grades, term_subject_results,
};

// ── Evaluations ────────────────────────────────────────────────────────

pub async fn insert_evaluation<C: ConnectionTrait>(
    db: &C,
    model: evaluations::ActiveModel,
) -> Result<evaluations::Model, AppError> {
    Ok(model.insert(db).await?)
}

pub async fn find_evaluation_by_id<C: ConnectionTrait>(
    db: &C,
    id: Uuid,
) -> Result<Option<evaluations::Model>, AppError> {
    Ok(evaluations::Entity::find_by_id(id)
        .filter(evaluations::Column::DeletedAt.is_null())
        .one(db)
        .await?)
}

pub async fn find_course_subject_in_course<C: ConnectionTrait>(
    db: &C,
    course_subject_id: Uuid,
    course_id: Uuid,
) -> Result<Option<crate::entities::course_subjects::Model>, AppError> {
    Ok(
        crate::entities::course_subjects::Entity::find_by_id(course_subject_id)
            .filter(crate::entities::course_subjects::Column::CourseId.eq(course_id))
            .filter(crate::entities::course_subjects::Column::DeletedAt.is_null())
            .one(db)
            .await?,
    )
}

pub async fn find_term_in_school_year<C: ConnectionTrait>(
    db: &C,
    term_id: Uuid,
    school_year_id: Uuid,
) -> Result<Option<crate::entities::academic_terms::Model>, AppError> {
    Ok(crate::entities::academic_terms::Entity::find_by_id(term_id)
        .filter(crate::entities::academic_terms::Column::SchoolYearId.eq(school_year_id))
        .one(db)
        .await?)
}

pub async fn find_course_subject_active<C: ConnectionTrait>(
    db: &C,
    id: Uuid,
) -> Result<Option<crate::entities::course_subjects::Model>, AppError> {
    Ok(crate::entities::course_subjects::Entity::find_by_id(id)
        .filter(crate::entities::course_subjects::Column::DeletedAt.is_null())
        .one(db)
        .await?)
}

pub async fn find_term_by_id<C: ConnectionTrait>(
    db: &C,
    id: Uuid,
) -> Result<Option<crate::entities::academic_terms::Model>, AppError> {
    Ok(crate::entities::academic_terms::Entity::find_by_id(id)
        .one(db)
        .await?)
}

pub async fn find_teacher_assignment_active<C: ConnectionTrait>(
    db: &C,
    id: Uuid,
) -> Result<Option<crate::entities::teacher_assignments::Model>, AppError> {
    Ok(crate::entities::teacher_assignments::Entity::find_by_id(id)
        .filter(crate::entities::teacher_assignments::Column::DeletedAt.is_null())
        .one(db)
        .await?)
}

/// Suma de `weight_percentage` de las evaluaciones activas de un par
/// `(course_subject_id, term_id)`. Excluye la evaluación con id
/// `exclude_id` para permitir actualizaciones que mantienen el peso.
///
/// Implementación: una sola consulta que devuelve las filas activas; la
/// suma se hace en memoria. Es O(N) en el número de evaluaciones del
/// par, no N+1 (no se ejecuta una consulta por fila).
pub async fn sum_active_weights<C: ConnectionTrait>(
    db: &C,
    course_subject_id: Uuid,
    term_id: Uuid,
    exclude_id: Option<Uuid>,
) -> Result<Decimal, AppError> {
    let rows = evaluations::Entity::find()
        .filter(evaluations::Column::CourseSubjectId.eq(course_subject_id))
        .filter(evaluations::Column::TermId.eq(term_id))
        .filter(evaluations::Column::DeletedAt.is_null())
        .all(db)
        .await?;

    let mut sum = Decimal::ZERO;
    for row in rows {
        if let Some(eid) = exclude_id
            && row.id == eid
        {
            continue;
        }
        if let Some(w) = row.weight_percentage {
            sum += w;
        }
    }
    Ok(sum)
}

pub async fn list_evaluations_paginated<C: ConnectionTrait>(
    db: &C,
    cursor: Option<(DateTime<Utc>, Uuid)>,
    fetch_limit: u64,
    course_subject_id: Option<Uuid>,
    term_id: Option<Uuid>,
    status: Option<crate::entities::sea_orm_active_enums::EvaluationStatus>,
    scope_course_subject_ids: Option<&[Uuid]>,
) -> Result<Vec<evaluations::Model>, AppError> {
    let mut condition = evaluations::Column::DeletedAt.is_null().into_condition();

    if let Some((ts, id)) = cursor {
        let filter = Expr::cust_with_values(
            "(evaluations.created_at, evaluations.id) < ($1::timestamptz, $2::uuid)",
            vec![Value::from(ts.naive_utc()), Value::from(id)],
        )
        .into_condition();
        condition = condition.add(filter);
    }
    if let Some(cs) = course_subject_id {
        condition = condition.add(evaluations::Column::CourseSubjectId.eq(cs));
    }
    if let Some(t) = term_id {
        condition = condition.add(evaluations::Column::TermId.eq(t));
    }
    if let Some(s) = status {
        condition = condition.add(evaluations::Column::Status.eq(s));
    }
    if let Some(ids) = scope_course_subject_ids {
        if ids.is_empty() {
            return Ok(Vec::new());
        }
        condition = condition.add(
            evaluations::Column::CourseSubjectId.is_in(ids.iter().copied()),
        );
    }

    let rows = evaluations::Entity::find()
        .filter(condition)
        .order_by_desc(evaluations::Column::CreatedAt)
        .order_by_desc(evaluations::Column::Id)
        .limit(fetch_limit)
        .all(db)
        .await?;

    Ok(rows)
}

pub async fn list_course_subjects_by_ids<C: ConnectionTrait>(
    db: &C,
    ids: Vec<Uuid>,
) -> Result<Vec<crate::entities::course_subjects::Model>, AppError> {
    if ids.is_empty() {
        return Ok(Vec::new());
    }
    Ok(crate::entities::course_subjects::Entity::find()
        .filter(crate::entities::course_subjects::Column::Id.is_in(ids))
        .filter(crate::entities::course_subjects::Column::DeletedAt.is_null())
        .all(db)
        .await?)
}

pub async fn list_terms_by_ids<C: ConnectionTrait>(
    db: &C,
    ids: Vec<Uuid>,
) -> Result<Vec<crate::entities::academic_terms::Model>, AppError> {
    if ids.is_empty() {
        return Ok(Vec::new());
    }
    Ok(crate::entities::academic_terms::Entity::find()
        .filter(crate::entities::academic_terms::Column::Id.is_in(ids))
        .all(db)
        .await?)
}

pub async fn soft_delete_evaluation<C: ConnectionTrait>(
    db: &C,
    id: Uuid,
    now: sea_orm::entity::prelude::DateTimeWithTimeZone,
) -> Result<bool, AppError> {
    let result = evaluations::Entity::update_many()
        .col_expr(evaluations::Column::DeletedAt, Expr::value(Some(now)))
        .filter(evaluations::Column::Id.eq(id))
        .filter(evaluations::Column::DeletedAt.is_null())
        .exec(db)
        .await?;
    Ok(result.rows_affected > 0)
}

// ── Audit log ──────────────────────────────────────────────────────────

pub async fn insert_audit_log<C: ConnectionTrait>(
    db: &C,
    entry: &crate::modules::grading::dto::AuditEntry<'_>,
) -> Result<(), AppError> {
    let now: sea_orm::entity::prelude::DateTimeWithTimeZone = chrono::Utc::now().into();
    let model = academic_audit_logs::ActiveModel {
        id: Set(Uuid::new_v4()),
        actor_user_id: Set(entry.actor_user_id),
        actor_employee_id: Set(entry.actor_employee_id),
        entity_table: Set(entry.entity_table.to_string()),
        entity_id: Set(entry.entity_id),
        action: Set(entry.action.to_string()),
        before_data: Set(entry.before_data.clone()),
        after_data: Set(entry.after_data.clone()),
        reason: Set(entry.reason.map(|s| s.to_string())),
        occurred_at: Set(now),
    };
    model.insert(db).await?;
    Ok(())
}

// ── Student evaluation grades ──────────────────────────────────────────

pub async fn insert_grade<C: ConnectionTrait>(
    db: &C,
    model: student_evaluation_grades::ActiveModel,
) -> Result<student_evaluation_grades::Model, AppError> {
    Ok(model.insert(db).await?)
}

pub async fn find_grade_by_id<C: ConnectionTrait>(
    db: &C,
    id: Uuid,
) -> Result<Option<student_evaluation_grades::Model>, AppError> {
    Ok(student_evaluation_grades::Entity::find_by_id(id)
        .one(db)
        .await?)
}

pub async fn find_active_grade_for_pair<C: ConnectionTrait>(
    db: &C,
    enrollment_id: Uuid,
    evaluation_id: Uuid,
) -> Result<Option<student_evaluation_grades::Model>, AppError> {
    Ok(student_evaluation_grades::Entity::find()
        .filter(student_evaluation_grades::Column::EnrollmentId.eq(enrollment_id))
        .filter(student_evaluation_grades::Column::EvaluationId.eq(evaluation_id))
        .filter(student_evaluation_grades::Column::VoidedAt.is_null())
        .one(db)
        .await?)
}

pub async fn find_enrollment_active<C: ConnectionTrait>(
    db: &C,
    id: Uuid,
) -> Result<Option<enrollments::Model>, AppError> {
    Ok(enrollments::Entity::find_by_id(id)
        .filter(enrollments::Column::DeletedAt.is_null())
        .one(db)
        .await?)
}

pub async fn find_employee_active<C: ConnectionTrait>(
    db: &C,
    id: Uuid,
) -> Result<Option<crate::entities::employees::Model>, AppError> {
    Ok(crate::entities::employees::Entity::find_by_id(id)
        .filter(crate::entities::employees::Column::DeletedAt.is_null())
        .one(db)
        .await?)
}

pub async fn list_grades_paginated<C: ConnectionTrait>(
    db: &C,
    cursor: Option<(DateTime<Utc>, Uuid)>,
    fetch_limit: u64,
    enrollment_id: Option<Uuid>,
    evaluation_id: Option<Uuid>,
    course_subject_id: Option<Uuid>,
    scope_course_subject_ids: Option<&[Uuid]>,
) -> Result<Vec<student_evaluation_grades::Model>, AppError> {
    let mut condition = student_evaluation_grades::Column::VoidedAt
        .is_null()
        .into_condition();

    if let Some((ts, id)) = cursor {
        let filter = Expr::cust_with_values(
            "(student_evaluation_grades.graded_at, student_evaluation_grades.id) < ($1::timestamptz, $2::uuid)",
            vec![Value::from(ts.naive_utc()), Value::from(id)],
        )
        .into_condition();
        condition = condition.add(filter);
    }
    if let Some(e) = enrollment_id {
        condition = condition.add(student_evaluation_grades::Column::EnrollmentId.eq(e));
    }
    if let Some(ev) = evaluation_id {
        condition = condition.add(student_evaluation_grades::Column::EvaluationId.eq(ev));
    }
    if let Some(cs) = course_subject_id {
        condition = condition.add(student_evaluation_grades::Column::CourseSubjectId.eq(cs));
    }
    if let Some(ids) = scope_course_subject_ids {
        if ids.is_empty() {
            return Ok(Vec::new());
        }
        condition = condition.add(
            student_evaluation_grades::Column::CourseSubjectId.is_in(ids.iter().copied()),
        );
    }

    let rows = student_evaluation_grades::Entity::find()
        .filter(condition)
        .order_by_desc(student_evaluation_grades::Column::GradedAt)
        .order_by_desc(student_evaluation_grades::Column::Id)
        .limit(fetch_limit)
        .all(db)
        .await?;

    Ok(rows)
}

/// Devuelve los IDs de `enrollments` cuya fila está vigente (`status` en
/// `('active', 'promoted')`, `deleted_at IS NULL`) y pertenece a un
/// curso del año escolar activo cuyo `homeroom_teacher_id` es el
/// empleado dado. Usado por el filtro de homeroom-view en `Grade*`:
/// una nota o consolidado cuya `course_subject_id` solo entra por
/// homeroom-view debe pasar también por esta verificación, porque la
/// visibilidad del guía se desvanece si el estudiante cambia de
/// curso (ADR-0010 D5-bis.2).
pub async fn list_active_enrollments_in_teacher_courses<C: ConnectionTrait>(
    db: &C,
    enrollment_ids: Vec<Uuid>,
    teacher_employee_id: Uuid,
) -> Result<Vec<Uuid>, AppError> {
    use crate::entities::sea_orm_active_enums::EnrollmentStatus;
    use crate::entities::{courses, enrollments};

    if enrollment_ids.is_empty() {
        return Ok(Vec::new());
    }

    let ids = enrollments::Entity::find()
        .select_only()
        .column(enrollments::Column::Id)
        .filter(enrollments::Column::Id.is_in(enrollment_ids))
        .filter(
            enrollments::Column::Status.is_in([
                EnrollmentStatus::Active,
                EnrollmentStatus::Promoted,
            ]),
        )
        .filter(enrollments::Column::DeletedAt.is_null())
        .inner_join(courses::Entity)
        .filter(courses::Column::HomeroomTeacherId.eq(teacher_employee_id))
        .filter(courses::Column::DeletedAt.is_null())
        .into_tuple::<Uuid>()
        .all(db)
        .await?;

    Ok(ids)
}

pub async fn list_evaluations_by_ids<C: ConnectionTrait>(
    db: &C,
    ids: Vec<Uuid>,
) -> Result<Vec<evaluations::Model>, AppError> {
    if ids.is_empty() {
        return Ok(Vec::new());
    }
    Ok(evaluations::Entity::find()
        .filter(evaluations::Column::Id.is_in(ids))
        .filter(evaluations::Column::DeletedAt.is_null())
        .all(db)
        .await?)
}

pub async fn void_grade<C: ConnectionTrait>(
    db: &C,
    id: Uuid,
    voided_by_employee_id: Option<Uuid>,
    void_reason: &str,
    now: sea_orm::entity::prelude::DateTimeWithTimeZone,
) -> Result<bool, AppError> {
    let result = student_evaluation_grades::Entity::update_many()
        .col_expr(
            student_evaluation_grades::Column::VoidedAt,
            Expr::value(Some(now)),
        )
        .col_expr(
            student_evaluation_grades::Column::VoidedByEmployeeId,
            Expr::value(voided_by_employee_id),
        )
        .col_expr(
            student_evaluation_grades::Column::VoidReason,
            Expr::value(Some(void_reason.to_string())),
        )
        .filter(student_evaluation_grades::Column::Id.eq(id))
        .filter(student_evaluation_grades::Column::VoidedAt.is_null())
        .exec(db)
        .await?;
    Ok(result.rows_affected > 0)
}

// ── Term subject results ──────────────────────────────────────────────

pub async fn insert_term_result<C: ConnectionTrait>(
    db: &C,
    model: term_subject_results::ActiveModel,
) -> Result<term_subject_results::Model, AppError> {
    Ok(model.insert(db).await?)
}

pub async fn find_term_result_by_id<C: ConnectionTrait>(
    db: &C,
    id: Uuid,
) -> Result<Option<term_subject_results::Model>, AppError> {
    Ok(term_subject_results::Entity::find_by_id(id).one(db).await?)
}

pub async fn find_term_result_by_triple<C: ConnectionTrait>(
    db: &C,
    enrollment_id: Uuid,
    course_subject_id: Uuid,
    term_id: Uuid,
) -> Result<Option<term_subject_results::Model>, AppError> {
    Ok(term_subject_results::Entity::find()
        .filter(term_subject_results::Column::EnrollmentId.eq(enrollment_id))
        .filter(term_subject_results::Column::CourseSubjectId.eq(course_subject_id))
        .filter(term_subject_results::Column::TermId.eq(term_id))
        .one(db)
        .await?)
}

pub async fn list_term_results_paginated<C: ConnectionTrait>(
    db: &C,
    cursor: Option<(DateTime<Utc>, Uuid)>,
    fetch_limit: u64,
    enrollment_id: Option<Uuid>,
    course_subject_id: Option<Uuid>,
    term_id: Option<Uuid>,
    scope_course_subject_ids: Option<&[Uuid]>,
) -> Result<Vec<term_subject_results::Model>, AppError> {
    let mut condition = term_subject_results::Column::ClosedAt
        .is_null()
        .into_condition();

    if let Some((ts, id)) = cursor {
        let filter = Expr::cust_with_values(
            "(term_subject_results.calculated_at, term_subject_results.id) < ($1::timestamptz, $2::uuid)",
            vec![Value::from(ts.naive_utc()), Value::from(id)],
        )
        .into_condition();
        condition = condition.add(filter);
    }
    if let Some(e) = enrollment_id {
        condition = condition.add(term_subject_results::Column::EnrollmentId.eq(e));
    }
    if let Some(cs) = course_subject_id {
        condition = condition.add(term_subject_results::Column::CourseSubjectId.eq(cs));
    }
    if let Some(t) = term_id {
        condition = condition.add(term_subject_results::Column::TermId.eq(t));
    }
    if let Some(ids) = scope_course_subject_ids {
        if ids.is_empty() {
            return Ok(Vec::new());
        }
        condition = condition.add(
            term_subject_results::Column::CourseSubjectId.is_in(ids.iter().copied()),
        );
    }

    let rows = term_subject_results::Entity::find()
        .filter(condition)
        .order_by_desc(term_subject_results::Column::CalculatedAt)
        .order_by_desc(term_subject_results::Column::Id)
        .limit(fetch_limit)
        .all(db)
        .await?;

    Ok(rows)
}

pub async fn list_enrollments_by_ids<C: ConnectionTrait>(
    db: &C,
    ids: Vec<Uuid>,
) -> Result<Vec<enrollments::Model>, AppError> {
    if ids.is_empty() {
        return Ok(Vec::new());
    }
    Ok(enrollments::Entity::find()
        .filter(enrollments::Column::Id.is_in(ids))
        .filter(enrollments::Column::DeletedAt.is_null())
        .all(db)
        .await?)
}
