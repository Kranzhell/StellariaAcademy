//! Queries del directorio: vínculos estudiante-representante.
//!
//! Tabla append-only: los vínculos se insertan y se eliminan (hard delete), sin
//! soft-delete. La unicidad del primario se garantiza en
//! `services/directory/links.rs` con el índice parcial `ux_student_primary_guardian`.

pub use super::_entities::student_guardians::{ActiveModel, Column, Entity, Model};
use loco_rs::model::query::{PageResponse, PaginationQuery, fetch_page};
use loco_rs::prelude::*;
use sea_orm::entity::prelude::*;

pub type StudentGuardians = Entity;

#[async_trait::async_trait]
impl ActiveModelBehavior for ActiveModel {}

impl Model {
    /// Cuenta los representantes primarios de un estudiante.
    ///
    /// # Errors
    ///
    /// Cuando falla la consulta.
    pub async fn count_primary_for_student(
        db: &impl ConnectionTrait,
        student_id: Uuid,
    ) -> ModelResult<u64> {
        Entity::find()
            .filter(Column::StudentId.eq(student_id))
            .filter(Column::IsPrimary.eq(true))
            .count(db)
            .await
            .map_err(ModelError::from)
    }

    /// Busca el vínculo de un representante con un estudiante.
    ///
    /// # Errors
    ///
    /// Cuando falla la consulta.
    pub async fn find_link(
        db: &impl ConnectionTrait,
        student_id: Uuid,
        guardian_id: Uuid,
    ) -> ModelResult<Option<Self>> {
        Ok(Entity::find()
            .filter(Column::StudentId.eq(student_id))
            .filter(Column::GuardianId.eq(guardian_id))
            .one(db)
            .await?)
    }

    /// Elimina el vínculo (tabla append-only: hard delete del vínculo).
    ///
    /// # Errors
    ///
    /// Cuando falla la eliminación.
    pub async fn delete_link(
        db: &impl ConnectionTrait,
        student_id: Uuid,
        guardian_id: Uuid,
    ) -> ModelResult<u64> {
        Ok(Entity::delete_many()
            .filter(Column::StudentId.eq(student_id))
            .filter(Column::GuardianId.eq(guardian_id))
            .exec(db)
            .await?
            .rows_affected)
    }

    /// Lista los representantes de un estudiante, paginados.
    ///
    /// # Errors
    ///
    /// Cuando falla la consulta paginada.
    pub async fn paginate_for_student(
        db: &DatabaseConnection,
        student_id: Uuid,
        query: &PaginationQuery,
    ) -> Result<PageResponse<Self>> {
        let select = Entity::find()
            .filter(Column::StudentId.eq(student_id))
            .order_by_asc(Column::CreatedAt)
            .order_by_asc(Column::Id);
        fetch_page(db, select, query).await
    }
}
