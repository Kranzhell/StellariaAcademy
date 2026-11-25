//! Soporte mínimo del entity `classrooms` generado desde `m0001`.
//!
//! La tabla y la columna `schedule_slots.classroom_id` son esquema legado
//! (ADR-0022): no hay consultas de dominio ni endpoints. Este único `impl`
//! mantiene satisfecho el contrato `ActiveModelBehavior` que exige SeaORM.

pub use super::_entities::classrooms::{ActiveModel, Column, Entity, Model};
use loco_rs::prelude::*;
use sea_orm::entity::prelude::*;

pub type Classrooms = Entity;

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
