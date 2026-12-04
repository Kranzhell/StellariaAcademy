
pub use super::_entities::student_guardians::{ActiveModel, Column, Entity, Model};
use loco_rs::model::query::{PageResponse, PaginationQuery, fetch_page};
use loco_rs::prelude::*;
use sea_orm::entity::prelude::*;

pub type StudentGuardians = Entity;

#[async_trait::async_trait]
impl ActiveModelBehavior for ActiveModel {}

impl Model {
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

    pub async fn count_links_for_guardian(
        db: &impl ConnectionTrait,
        guardian_id: Uuid,
    ) -> ModelResult<u64> {
        Entity::find()
            .filter(Column::GuardianId.eq(guardian_id))
            .count(db)
            .await
            .map_err(ModelError::from)
    }

    pub async fn list_primary_for_students(
        db: &impl ConnectionTrait,
        student_ids: &[Uuid],
    ) -> ModelResult<Vec<Self>> {
        if student_ids.is_empty() {
            return Ok(Vec::new());
        }
        Ok(Entity::find()
            .filter(Column::StudentId.is_in(student_ids.to_vec()))
            .filter(Column::IsPrimary.eq(true))
            .order_by_asc(Column::CreatedAt)
            .order_by_asc(Column::Id)
            .all(db)
            .await?)
    }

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
