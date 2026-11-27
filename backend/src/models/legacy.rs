//! Contrato SeaORM obligatorio para entidades de esquema legado.
//!
//! `m0001` crea `classrooms` y el entity generado (`models/_entities/`) deriva
//! `EntityTrait`, que exige `ActiveModelBehavior`. No hay consultas de dominio
//! ni endpoints: ADR-0022 retiró el módulo de Aulas. Este impl es solo el
//! mínimo para que el derive compile; el anti-FOUC de `updated_at` se mantiene
//! igual que en el resto de entidades.

use loco_rs::prelude::*;
use sea_orm::entity::prelude::*;

#[async_trait::async_trait]
impl ActiveModelBehavior for super::_entities::classrooms::ActiveModel {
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
