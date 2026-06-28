use sea_orm::{
    ActiveModelTrait, ColumnTrait, ConnectionTrait, DatabaseConnection, EntityTrait, Order,
    QueryFilter, QueryOrder, Set,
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

// ── Academic terms ────────────────────────────────────────────────────

pub async fn insert_academic_term<C: ConnectionTrait>(
    db: &C,
    model: academic_terms::ActiveModel,
) -> Result<academic_terms::Model, AppError> {
    let inserted = model.insert(db).await?;
    Ok(inserted)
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

// ── Academic levels ───────────────────────────────────────────────────

pub async fn insert_academic_level<C: ConnectionTrait>(
    db: &C,
    model: academic_levels::ActiveModel,
) -> Result<academic_levels::Model, AppError> {
    let inserted = model.insert(db).await?;
    Ok(inserted)
}

pub async fn list_academic_levels(
    db: &DatabaseConnection,
) -> Result<Vec<academic_levels::Model>, AppError> {
    Ok(academic_levels::Entity::find()
        .order_by(academic_levels::Column::LevelNumber, Order::Asc)
        .all(db)
        .await?)
}
