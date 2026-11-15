//! Queries de matrículas: cursos.
//!
//! Solo consultas y scopes tipados. La auto-asignación del Docente de Aula y
//! la validación de año cerrado viven en `services/enrollments/courses.rs`.

pub use super::_entities::courses::{ActiveModel, Column, Entity, Model};
use loco_rs::model::query::{PageResponse, PaginationQuery, fetch_page};
use loco_rs::prelude::*;
use sea_orm::entity::prelude::*;

use super::academic_levels;

pub type Courses = Entity;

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
    /// Busca un curso activo (sin soft-delete) por id.
    ///
    /// # Errors
    ///
    /// Cuando no existe o está borrado.
    pub async fn find_active_by_id(db: &impl ConnectionTrait, id: Uuid) -> ModelResult<Self> {
        Entity::find_by_id(id)
            .filter(Column::DeletedAt.is_null())
            .one(db)
            .await?
            .ok_or(ModelError::EntityNotFound)
    }

    /// Busca un curso activo junto con su nivel académico.
    ///
    /// # Errors
    ///
    /// Cuando el curso no existe, está borrado o su nivel no está disponible.
    pub async fn find_active_with_level(
        db: &impl ConnectionTrait,
        id: Uuid,
    ) -> ModelResult<(Self, academic_levels::Model)> {
        Entity::find_by_id(id)
            .filter(Column::DeletedAt.is_null())
            .find_also_related(academic_levels::Entity)
            .one(db)
            .await?
            .and_then(|(course, level)| level.map(|level| (course, level)))
            .ok_or(ModelError::EntityNotFound)
    }

    /// Lista cursos activos con su nivel, paginados y filtrables por año,
    /// nivel y docente de aula.
    ///
    /// # Errors
    ///
    /// Cuando falla la consulta paginada.
    pub async fn paginate_active_with_level(
        db: &DatabaseConnection,
        query: &PaginationQuery,
        school_year_id: Option<Uuid>,
        academic_level_id: Option<Uuid>,
        homeroom_teacher_id: Option<Uuid>,
    ) -> Result<PageResponse<(Self, Option<academic_levels::Model>)>> {
        let mut select = Entity::find()
            .filter(Column::DeletedAt.is_null())
            .find_also_related(academic_levels::Entity);
        if let Some(school_year_id) = school_year_id {
            select = select.filter(Column::SchoolYearId.eq(school_year_id));
        }
        if let Some(academic_level_id) = academic_level_id {
            select = select.filter(Column::AcademicLevelId.eq(academic_level_id));
        }
        if let Some(homeroom_teacher_id) = homeroom_teacher_id {
            select = select.filter(Column::HomeroomTeacherId.eq(homeroom_teacher_id));
        }
        select = select
            .order_by_desc(Column::CreatedAt)
            .order_by_desc(Column::Id);
        fetch_page(db, select, query).await
    }
}
