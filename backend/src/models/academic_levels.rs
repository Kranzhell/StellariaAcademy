//! Queries del calendario: niveles académicos.
//!
//! Los 15 niveles se siembran con la migración (`m0002_seed_academic_levels`).
//! Solo se consultan y se habilita/deshabilita su `is_active`.

pub use super::_entities::academic_levels::{ActiveModel, Column, Entity, Model};
use loco_rs::prelude::*;
use sea_orm::{ColumnTrait, entity::prelude::*};

use super::_entities::sea_orm_active_enums::AcademicStage;

pub type AcademicLevels = Entity;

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
    /// Lista los nueve niveles impartidos (Preescolar y Primaria) en orden.
    ///
    /// Los niveles de Bachillerato siguen en la BD por `m0002`, pero quedan
    /// fuera del contrato desde ADR-0021.
    ///
    /// # Errors
    ///
    /// Cuando falla la consulta.
    pub async fn list_all(db: &DatabaseConnection) -> ModelResult<Vec<Self>> {
        Ok(Entity::find()
            .filter(Column::Stage.ne(AcademicStage::HighSchool))
            .order_by_asc(Column::StageOrder)
            .order_by_asc(Column::LevelNumber)
            .all(db)
            .await?)
    }

    /// Busca un nivel por id.
    ///
    /// # Errors
    ///
    /// Cuando no existe o falla la consulta.
    pub async fn find_by_uuid(db: &DatabaseConnection, id: Uuid) -> ModelResult<Self> {
        Entity::find_by_id(id)
            .one(db)
            .await?
            .ok_or(ModelError::EntityNotFound)
    }
}

// implement your write-oriented logic here
impl ActiveModel {}

// implement your custom finders, selectors oriented logic here
impl Entity {}
