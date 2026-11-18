//! Perfil de identidad del plantel: fila singleton del membrete y el logo.
//!
//! Solo el finder de la fila 1 vive aquí; las mutaciones transaccionales y la
//! caché en memoria pertenecen a `services/school_profile`.

pub use super::_entities::school_profile::{ActiveModel, Column, Entity, Model};
use loco_rs::prelude::*;
use sea_orm::entity::prelude::*;

/// Identificador de la única fila permitida por `CHECK (id = 1)`.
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
    /// Carga la fila singleton (siempre presente gracias a la migración).
    ///
    /// # Errors
    ///
    /// Cuando la fila no existe o falla la consulta.
    pub async fn load(db: &impl ConnectionTrait) -> ModelResult<Self> {
        Entity::find_by_id(SCHOOL_PROFILE_ID)
            .one(db)
            .await?
            .ok_or(ModelError::EntityNotFound)
    }
}
