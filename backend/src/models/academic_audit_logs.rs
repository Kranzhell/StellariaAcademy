pub use super::_entities::academic_audit_logs::{ActiveModel, Entity, Model};
use sea_orm::entity::prelude::*;
pub type AcademicAuditLogs = Entity;

#[async_trait::async_trait]
impl ActiveModelBehavior for ActiveModel {
    async fn before_save<C>(self, _db: &C, _insert: bool) -> std::result::Result<Self, DbErr>
    where
        C: ConnectionTrait,
    {
        Ok(self)
    }
}

impl Model {}

impl ActiveModel {}

impl Entity {}
