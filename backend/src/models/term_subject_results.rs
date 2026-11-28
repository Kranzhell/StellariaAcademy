//! Queries de resultados de lapso: consolidado por estudiante y materia.
//!
//! El cálculo por régimen (ponderado exacto, síntesis EBRA o resumen
//! descriptivo) vive en `services/grading/term_results.rs`; aquí solo se leen y
//! filtran filas.

pub use super::_entities::term_subject_results::{ActiveModel, Column, Entity, Model};
use loco_rs::model::query::{PageResponse, PaginationQuery, fetch_page};
use loco_rs::prelude::*;
use sea_orm::{QueryOrder, entity::prelude::*};

pub type TermSubjectResults = Entity;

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
    /// Busca un resultado de lapso por id.
    ///
    /// # Errors
    ///
    /// Cuando no existe.
    pub async fn find_any_by_id(db: &impl ConnectionTrait, id: Uuid) -> ModelResult<Self> {
        Entity::find_by_id(id)
            .one(db)
            .await?
            .ok_or(ModelError::EntityNotFound)
    }

    /// Busca el resultado de un estudiante en una materia y lapso.
    ///
    /// # Errors
    ///
    /// Cuando falla la consulta.
    pub async fn find_for(
        db: &impl ConnectionTrait,
        enrollment_id: Uuid,
        course_subject_id: Uuid,
        term_id: Uuid,
    ) -> ModelResult<Option<Self>> {
        Ok(Entity::find()
            .filter(Column::EnrollmentId.eq(enrollment_id))
            .filter(Column::CourseSubjectId.eq(course_subject_id))
            .filter(Column::TermId.eq(term_id))
            .one(db)
            .await?)
    }

    /// Lista resultados de lapso de una materia de curso, paginados y
    /// filtrables por lapso.
    ///
    /// # Errors
    ///
    /// Cuando falla la consulta paginada.
    pub async fn paginate_for_course_subject(
        db: &DatabaseConnection,
        course_subject_id: Uuid,
        term_id: Option<Uuid>,
        query: &PaginationQuery,
    ) -> Result<PageResponse<Self>> {
        let mut select = Entity::find().filter(Column::CourseSubjectId.eq(course_subject_id));
        if let Some(term_id) = term_id {
            select = select.filter(Column::TermId.eq(term_id));
        }
        select = select
            .order_by_asc(Column::TermId)
            .order_by_asc(Column::EnrollmentId)
            .order_by_asc(Column::Id);
        fetch_page(db, select, query).await
    }

    /// Lista todos los resultados de lapso de una matrícula, ordenados por
    /// materia y lapso. Es la base del boletín integral.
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
            .order_by_asc(Column::TermId)
            .all(db)
            .await?)
    }

    /// Resultados de lapso de un conjunto de matrículas en una sola consulta.
    ///
    /// # Errors
    ///
    /// Cuando falla la consulta.
    pub async fn list_for_enrollments(
        db: &impl ConnectionTrait,
        enrollment_ids: &[Uuid],
    ) -> ModelResult<Vec<Self>> {
        if enrollment_ids.is_empty() {
            return Ok(Vec::new());
        }
        Ok(Entity::find()
            .filter(Column::EnrollmentId.is_in(enrollment_ids.to_vec()))
            .order_by_asc(Column::EnrollmentId)
            .order_by_asc(Column::CourseSubjectId)
            .order_by_asc(Column::TermId)
            .all(db)
            .await?)
    }

    /// Lista los resultados de lapso de una materia de curso en todas sus
    /// matrículas, ordenados por matrícula y lapso.
    ///
    /// # Errors
    ///
    /// Cuando falla la consulta.
    pub async fn list_for_course_subject(
        db: &impl ConnectionTrait,
        course_subject_id: Uuid,
    ) -> ModelResult<Vec<Self>> {
        Ok(Entity::find()
            .filter(Column::CourseSubjectId.eq(course_subject_id))
            .order_by_asc(Column::EnrollmentId)
            .order_by_asc(Column::TermId)
            .all(db)
            .await?)
    }

    /// Lista los resultados de lapso de una materia en un lapso concreto.
    ///
    /// # Errors
    ///
    /// Cuando falla la consulta.
    pub async fn list_for_term(
        db: &impl ConnectionTrait,
        course_subject_id: Uuid,
        term_id: Uuid,
    ) -> ModelResult<Vec<Self>> {
        Ok(Entity::find()
            .filter(Column::CourseSubjectId.eq(course_subject_id))
            .filter(Column::TermId.eq(term_id))
            .order_by_asc(Column::EnrollmentId)
            .all(db)
            .await?)
    }

    /// Indica si la matrícula tiene consolidado de lapso (ADR-0027).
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
