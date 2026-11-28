//! Queries de resultados anuales: consolidado por estudiante y materia.
//!
//! El cálculo por régimen (literal `A`–`E` o promoción descriptiva) vive en
//! `services/grading/annual.rs`; aquí solo se leen y filtran filas.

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
    /// Busca un resultado anual por id.
    ///
    /// # Errors
    ///
    /// `404` si no existe.
    pub async fn find_by_id(db: &impl ConnectionTrait, id: Uuid) -> ModelResult<Self> {
        Entity::find_by_id(id)
            .one(db)
            .await?
            .ok_or(ModelError::EntityNotFound)
    }

    /// Busca el resultado anual de un estudiante en una materia.
    ///
    /// # Errors
    ///
    /// Cuando falla la consulta.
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

    /// Lista los resultados anuales de una materia de curso, paginados y
    /// filtrables por matrícula.
    ///
    /// # Errors
    ///
    /// Cuando falla la consulta paginada.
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

    /// Lista todos los resultados anuales de una matrícula.
    ///
    /// # Errors
    ///
    /// Cuando falla la consulta.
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

    /// Indica si la matrícula tiene definitiva anual (ADR-0027).
    ///
    /// # Errors
    ///
    /// Cuando falla la consulta.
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
