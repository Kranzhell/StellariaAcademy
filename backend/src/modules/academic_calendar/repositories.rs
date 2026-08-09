use chrono::{DateTime, Utc};
use sea_orm::sea_query::{Expr, IntoCondition, Value};
use sea_orm::{
    ActiveModelTrait, ColumnTrait, ConnectionTrait, DatabaseConnection, EntityTrait, Order,
    QueryFilter, QueryOrder, QuerySelect, Set,
};
use uuid::Uuid;

use crate::core::errors::AppError;
use crate::entities::{academic_levels, academic_terms, school_years};

// ── School years ──────────────────────────────────────────────────────

pub async fn insert_school_year<C: ConnectionTrait>(
    db: &C,
    model: school_years::ActiveModel,
) -> Result<school_years::Model, AppError> {
    let inserted = model.insert(db).await?;
    Ok(inserted)
}

pub async fn update_school_year<C: ConnectionTrait>(
    db: &C,
    model: school_years::ActiveModel,
) -> Result<school_years::Model, AppError> {
    let updated = model.update(db).await?;
    Ok(updated)
}

pub async fn find_school_year_by_id<C: ConnectionTrait>(
    db: &C,
    id: Uuid,
) -> Result<Option<school_years::Model>, AppError> {
    Ok(school_years::Entity::find_by_id(id).one(db).await?)
}

pub async fn find_current_school_year<C: ConnectionTrait>(
    db: &C,
) -> Result<Option<school_years::Model>, AppError> {
    Ok(school_years::Entity::find()
        .filter(school_years::Column::IsCurrent.eq(true))
        .one(db)
        .await?)
}

pub async fn clear_current_school_year<C: ConnectionTrait>(db: &C) -> Result<u64, AppError> {
    let current = find_current_school_year(db).await?;
    let Some(current) = current else {
        return Ok(0);
    };
    let mut active: school_years::ActiveModel = current.into();
    active.is_current = Set(false);
    active.update(db).await?;
    Ok(1)
}

pub async fn list_school_years(
    db: &DatabaseConnection,
) -> Result<Vec<school_years::Model>, AppError> {
    Ok(school_years::Entity::find()
        .order_by(school_years::Column::StartDate, Order::Desc)
        .all(db)
        .await?)
}

/// Lista años escolares con paginación cursor-based. El caller debe solicitar
/// `fetch_limit` elementos (típicamente `effective_limit() + 1`) para que
/// [`crate::core::pagination::build_page`] detecte si hay página siguiente.
/// Ordena por `(created_at DESC, id DESC)`.
pub async fn list_school_years_paginated<C: ConnectionTrait>(
    db: &C,
    cursor: Option<(DateTime<Utc>, Uuid)>,
    fetch_limit: u64,
) -> Result<Vec<school_years::Model>, AppError> {
    let mut condition = Option::<sea_orm::sea_query::Condition>::None;

    if let Some((ts, id)) = cursor {
        let filter = Expr::cust_with_values(
            "(school_years.created_at, school_years.id) < ($1::timestamptz, $2::uuid)",
            vec![Value::from(ts.naive_utc()), Value::from(id)],
        )
        .into_condition();
        condition = Some(filter);
    }

    let mut query = school_years::Entity::find()
        .order_by_desc(school_years::Column::CreatedAt)
        .order_by_desc(school_years::Column::Id)
        .limit(fetch_limit);

    if let Some(cond) = condition {
        query = query.filter(cond);
    }

    Ok(query.all(db).await?)
}

// ── Academic terms ────────────────────────────────────────────────────

pub async fn insert_academic_term<C: ConnectionTrait>(
    db: &C,
    model: academic_terms::ActiveModel,
) -> Result<academic_terms::Model, AppError> {
    let inserted = model.insert(db).await?;
    Ok(inserted)
}

pub async fn update_academic_term<C: ConnectionTrait>(
    db: &C,
    model: academic_terms::ActiveModel,
) -> Result<academic_terms::Model, AppError> {
    let updated = model.update(db).await?;
    Ok(updated)
}

pub async fn find_academic_term_by_id<C: ConnectionTrait>(
    db: &C,
    id: Uuid,
) -> Result<Option<academic_terms::Model>, AppError> {
    Ok(academic_terms::Entity::find_by_id(id).one(db).await?)
}

pub async fn list_terms_by_school_year(
    db: &DatabaseConnection,
    school_year_id: Uuid,
) -> Result<Vec<academic_terms::Model>, AppError> {
    Ok(academic_terms::Entity::find()
        .filter(academic_terms::Column::SchoolYearId.eq(school_year_id))
        .order_by(academic_terms::Column::TermNumber, Order::Asc)
        .all(db)
        .await?)
}

/// Lista lapsos de un año escolar con paginación cursor-based. El caller debe
/// solicitar `fetch_limit` elementos (típicamente `effective_limit() + 1`) para
/// que [`crate::core::pagination::build_page`] detecte si hay página siguiente.
/// Ordena por `(created_at DESC, id DESC)`.
pub async fn list_terms_by_school_year_paginated<C: ConnectionTrait>(
    db: &C,
    school_year_id: Uuid,
    cursor: Option<(DateTime<Utc>, Uuid)>,
    fetch_limit: u64,
) -> Result<Vec<academic_terms::Model>, AppError> {
    let mut condition = academic_terms::Column::SchoolYearId
        .eq(school_year_id)
        .into_condition();

    if let Some((ts, id)) = cursor {
        let filter = Expr::cust_with_values(
            "(academic_terms.created_at, academic_terms.id) < ($1::timestamptz, $2::uuid)",
            vec![Value::from(ts.naive_utc()), Value::from(id)],
        )
        .into_condition();
        condition = condition.add(filter);
    }

    let rows = academic_terms::Entity::find()
        .filter(condition)
        .order_by_desc(academic_terms::Column::CreatedAt)
        .order_by_desc(academic_terms::Column::Id)
        .limit(fetch_limit)
        .all(db)
        .await?;

    Ok(rows)
}

// ── Academic levels ───────────────────────────────────────────────────

pub async fn insert_academic_level<C: ConnectionTrait>(
    db: &C,
    model: academic_levels::ActiveModel,
) -> Result<academic_levels::Model, AppError> {
    let inserted = model.insert(db).await?;
    Ok(inserted)
}

pub async fn find_academic_level_by_id<C: ConnectionTrait>(
    db: &C,
    id: Uuid,
) -> Result<Option<academic_levels::Model>, AppError> {
    Ok(academic_levels::Entity::find_by_id(id).one(db).await?)
}

pub async fn list_academic_levels(
    db: &DatabaseConnection,
) -> Result<Vec<academic_levels::Model>, AppError> {
    Ok(academic_levels::Entity::find()
        .order_by(academic_levels::Column::LevelNumber, Order::Asc)
        .all(db)
        .await?)
}

/// Lista niveles académicos con paginación cursor-based. El caller debe solicitar
/// `fetch_limit` elementos (típicamente `effective_limit() + 1`) para que
/// [`crate::core::pagination::build_page`] detecte si hay página siguiente.
/// Ordena por `(level_number ASC, id ASC)` — el nivel tiene orden natural.
pub async fn list_academic_levels_paginated<C: ConnectionTrait>(
    db: &C,
    cursor: Option<(DateTime<Utc>, Uuid)>,
    fetch_limit: u64,
) -> Result<Vec<academic_levels::Model>, AppError> {
    let mut condition = Option::<sea_orm::sea_query::Condition>::None;

    if let Some((ts, id)) = cursor {
        let filter = Expr::cust_with_values(
            "(academic_levels.created_at, academic_levels.id) < ($1::timestamptz, $2::uuid)",
            vec![Value::from(ts.naive_utc()), Value::from(id)],
        )
        .into_condition();
        condition = Some(filter);
    }

    let mut query = academic_levels::Entity::find()
        .order_by(academic_levels::Column::LevelNumber, Order::Asc)
        .order_by(academic_levels::Column::Id, Order::Asc)
        .limit(fetch_limit);

    if let Some(cond) = condition {
        query = query.filter(cond);
    }

    Ok(query.all(db).await?)
}
