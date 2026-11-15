//! Queries de evaluaciones: definiciones de evaluación por materia y lapso.
//!
//! Solo consultas y scopes tipados. El ciclo de vida, el tope de pesos y las
//! validaciones de ventana temporal viven en `services/grading/evaluations.rs`.

pub use super::_entities::evaluations::{ActiveModel, Column, Entity, Model};
use loco_rs::model::query::{PageResponse, PaginationQuery, fetch_page};
use loco_rs::prelude::*;
use sea_orm::{QueryOrder, QuerySelect, entity::prelude::*};

use super::_entities::sea_orm_active_enums::EvaluationStatus;

pub type Evaluations = Entity;

/// Filtros de listado de evaluaciones de una materia de curso.
#[derive(Debug, Default, Clone, Copy)]
pub struct EvaluationFilters {
    pub term_id: Option<Uuid>,
    pub status: Option<EvaluationStatus>,
}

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
    /// Busca una evaluación activa (sin soft-delete) por id.
    ///
    /// # Errors
    ///
    /// Cuando no existe o está borrada.
    pub async fn find_active_by_id(db: &impl ConnectionTrait, id: Uuid) -> ModelResult<Self> {
        Entity::find_by_id(id)
            .filter(Column::DeletedAt.is_null())
            .one(db)
            .await?
            .ok_or(ModelError::EntityNotFound)
    }

    /// Lista evaluaciones activas de una materia de curso, paginadas y
    /// filtrables por lapso y estado.
    ///
    /// # Errors
    ///
    /// Cuando falla la consulta paginada.
    pub async fn paginate_active_for_course_subject(
        db: &DatabaseConnection,
        course_subject_id: Uuid,
        query: &PaginationQuery,
        filters: &EvaluationFilters,
    ) -> Result<PageResponse<Self>> {
        let mut select = Entity::find()
            .filter(Column::CourseSubjectId.eq(course_subject_id))
            .filter(Column::DeletedAt.is_null());
        if let Some(term_id) = filters.term_id {
            select = select.filter(Column::TermId.eq(term_id));
        }
        if let Some(status) = filters.status {
            select = select.filter(Column::Status.eq(status));
        }
        select = select
            .order_by_asc(Column::TermId)
            .order_by_asc(Column::EvaluationNumber)
            .order_by_asc(Column::Id);
        fetch_page(db, select, query).await
    }

    /// Evaluaciones que cuentan para el tope de pesos de un lapso: activas
    /// (sin soft-delete) y no canceladas. Las canceladas liberan su peso.
    ///
    /// # Errors
    ///
    /// Cuando falla la consulta.
    pub async fn list_weight_counting(
        db: &impl ConnectionTrait,
        course_subject_id: Uuid,
        term_id: Uuid,
    ) -> ModelResult<Vec<Self>> {
        Ok(Entity::find()
            .filter(Column::CourseSubjectId.eq(course_subject_id))
            .filter(Column::TermId.eq(term_id))
            .filter(Column::DeletedAt.is_null())
            .filter(Column::Status.ne(EvaluationStatus::Cancelled))
            .all(db)
            .await?)
    }

    /// Evaluaciones que entran al cierre de lapso: activas y en estado
    /// `published` o `closed` (excluye borradores y canceladas).
    ///
    /// # Errors
    ///
    /// Cuando falla la consulta.
    pub async fn list_gradable_for_term(
        db: &impl ConnectionTrait,
        course_subject_id: Uuid,
        term_id: Uuid,
    ) -> ModelResult<Vec<Self>> {
        Ok(Entity::find()
            .filter(Column::CourseSubjectId.eq(course_subject_id))
            .filter(Column::TermId.eq(term_id))
            .filter(Column::DeletedAt.is_null())
            .filter(Column::Status.is_in([EvaluationStatus::Published, EvaluationStatus::Closed]))
            .order_by_asc(Column::EvaluationNumber)
            .all(db)
            .await?)
    }

    /// Siguiente número de evaluación dentro de `(course_subject, term)`.
    ///
    /// # Errors
    ///
    /// Cuando falla la consulta.
    pub async fn next_number(
        db: &impl ConnectionTrait,
        course_subject_id: Uuid,
        term_id: Uuid,
    ) -> ModelResult<i32> {
        let max: Option<i32> = Entity::find()
            .filter(Column::CourseSubjectId.eq(course_subject_id))
            .filter(Column::TermId.eq(term_id))
            .filter(Column::DeletedAt.is_null())
            .select_only()
            .column_as(Column::EvaluationNumber.max(), "max_number")
            .into_tuple()
            .one(db)
            .await?
            .flatten();
        Ok(max.map_or(1, |value| value + 1))
    }
}
