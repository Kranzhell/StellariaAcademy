use chrono::{DateTime, Utc};
use sea_orm::sea_query::{Expr, IntoCondition, Value};
use sea_orm::{
    ActiveModelTrait, ColumnTrait, ConnectionTrait, EntityTrait, QueryFilter, QueryOrder,
    QuerySelect,
};
use uuid::Uuid;

use crate::core::errors::AppError;
use crate::entities::classrooms;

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
