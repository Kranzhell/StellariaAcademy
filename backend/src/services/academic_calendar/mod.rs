pub mod levels;
pub mod terms;
pub mod years;

use loco_rs::prelude::*;
use sea_orm::{ColumnTrait, ConnectionTrait, EntityTrait, QueryFilter};
use uuid::Uuid;

use crate::models::_entities::{school_years, sea_orm_active_enums::SchoolYearStatus};

pub async fn is_school_year_closed(db: &impl ConnectionTrait, id: Uuid) -> Result<bool> {
    Ok(school_years::Entity::find_by_id(id)
        .one(db)
        .await?
        .is_some_and(|year| year.status == SchoolYearStatus::Closed))
}

pub async fn any_school_year_closed(db: &impl ConnectionTrait, ids: &[Uuid]) -> Result<bool> {
    if ids.is_empty() {
        return Ok(false);
    }
    Ok(school_years::Entity::find()
        .filter(school_years::Column::Id.is_in(ids.to_vec()))
        .filter(school_years::Column::Status.eq(SchoolYearStatus::Closed))
        .one(db)
        .await?
        .is_some())
}
