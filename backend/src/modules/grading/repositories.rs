use chrono::{DateTime, Utc};
use sea_orm::prelude::Decimal;
use sea_orm::sea_query::{Expr, IntoCondition, Value};
use sea_orm::{
    ActiveModelTrait, ColumnTrait, ConnectionTrait, EntityTrait, QueryFilter, QueryOrder,
    QuerySelect, Set,
};
use uuid::Uuid;

use crate::core::errors::AppError;
use crate::entities::{academic_audit_logs, evaluations};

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
