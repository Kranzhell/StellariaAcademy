use chrono::{DateTime, Utc};
use sea_orm::sea_query::{Expr, IntoCondition, Value};
use sea_orm::{
    ActiveModelTrait, ColumnTrait, ConnectionTrait, EntityTrait, QueryFilter, QueryOrder,
    QuerySelect,
};
use uuid::Uuid;

use crate::core::errors::AppError;
use crate::entities::subjects;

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
