
pub use super::_entities::school_profile::{ActiveModel, Column, Entity, Model};
use loco_rs::prelude::*;
use sea_orm::entity::prelude::*;

pub const SCHOOL_PROFILE_ID: i16 = 1;

#[async_trait::async_trait]
impl ActiveModelBehavior for ActiveModel {
    async fn before_save<C>(self, _db: &C, insert: bool) -> std::result::Result<Self, DbErr>
    where
        C: ConnectionTrait,
    {
        if !insert && self.updated_at.is_unchanged() {
            let mut this = self;
            this.updated_at = sea_orm::ActiveValue::Set(chrono::Utc::now().into());
            Ok(this)
        } else {
            Ok(self)
        }
    }
}

impl Model {
    pub async fn load(db: &impl ConnectionTrait) -> ModelResult<Self> {
        Entity::find_by_id(SCHOOL_PROFILE_ID)
            .one(db)
            .await?
            .ok_or(ModelError::EntityNotFound)
    }
}
