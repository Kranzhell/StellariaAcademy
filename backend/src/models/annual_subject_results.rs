
pub use super::_entities::annual_subject_results::{ActiveModel, Column, Entity, Model};
use loco_rs::model::query::{PageResponse, PaginationQuery, fetch_page};
use loco_rs::prelude::*;
use sea_orm::{QueryOrder, entity::prelude::*};

pub type AnnualSubjectResults = Entity;

#[async_trait::async_trait]
impl ActiveModelBehavior for ActiveModel {
    async fn before_save<C>(self, _db: &C, _insert: bool) -> std::result::Result<Self, DbErr>
    where
        C: ConnectionTrait,
    {
        Ok(self)
    }
}

impl Model {
    pub async fn find_by_id(db: &impl ConnectionTrait, id: Uuid) -> ModelResult<Self> {
        Entity::find_by_id(id)
            .one(db)
            .await?
            .ok_or(ModelError::EntityNotFound)
    }

    pub async fn find_for(
        db: &impl ConnectionTrait,
        enrollment_id: Uuid,
        course_subject_id: Uuid,
    ) -> ModelResult<Option<Self>> {
        Ok(Entity::find()
            .filter(Column::EnrollmentId.eq(enrollment_id))
            .filter(Column::CourseSubjectId.eq(course_subject_id))
            .one(db)
            .await?)
    }

    pub async fn paginate_for_course_subject(
        db: &DatabaseConnection,
        course_subject_id: Uuid,
        enrollment_id: Option<Uuid>,
        query: &PaginationQuery,
    ) -> Result<PageResponse<Self>> {
        let mut select = Entity::find().filter(Column::CourseSubjectId.eq(course_subject_id));
        if let Some(enrollment_id) = enrollment_id {
            select = select.filter(Column::EnrollmentId.eq(enrollment_id));
        }
        select = select
            .order_by_asc(Column::EnrollmentId)
            .order_by_asc(Column::Id);
        fetch_page(db, select, query).await
    }

    pub async fn list_for_enrollment(
        db: &impl ConnectionTrait,
        enrollment_id: Uuid,
    ) -> ModelResult<Vec<Self>> {
        Ok(Entity::find()
            .filter(Column::EnrollmentId.eq(enrollment_id))
            .order_by_asc(Column::CourseSubjectId)
            .all(db)
            .await?)
    }

    pub async fn exists_for_enrollment(
        db: &impl ConnectionTrait,
        enrollment_id: Uuid,
    ) -> ModelResult<bool> {
        let count = Entity::find()
            .filter(Column::EnrollmentId.eq(enrollment_id))
            .count(db)
            .await?;
        Ok(count > 0)
    }
}
