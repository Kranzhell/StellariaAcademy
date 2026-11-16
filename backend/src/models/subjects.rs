//! Queries de matrículas: materias.
//!
//! Solo consultas y scopes tipados. La orquestación transaccional vive en
//! `services/enrollments/subjects.rs`. La escala de calificación **no** es un
//! campo de la materia: se deriva de la etapa del nivel del curso.

pub use super::_entities::subjects::{ActiveModel, Column, Entity, Model};
use loco_rs::model::query::{PageResponse, PaginationQuery, paginate as paginate_query};
use loco_rs::prelude::*;
use sea_orm::entity::prelude::*;

pub type Subjects = Entity;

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
    /// Busca una materia activa (sin soft-delete) por id.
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

    /// Lista todas las materias activas, ordenadas por nombre.
    ///
    /// Es la base del filtrado por alcance: el alcance vive en el `code`, así
    /// que se resuelve en Rust sobre el catálogo activo.
    ///
    /// # Errors
    ///
    /// Cuando falla la consulta.
    pub async fn list_active(
        db: &impl ConnectionTrait,
        is_specialty: Option<bool>,
    ) -> ModelResult<Vec<Self>> {
        let mut select = Entity::find().filter(Column::DeletedAt.is_null());
        if let Some(is_specialty) = is_specialty {
            select = select.filter(Column::IsSpecialty.eq(is_specialty));
        }
        Ok(select
            .order_by_asc(Column::Name)
            .order_by_asc(Column::Id)
            .all(db)
            .await?)
    }

    /// Lista materias activas paginadas, con filtro opcional por especialidad.
    ///
    /// # Errors
    ///
    /// Cuando falla la consulta paginada.
    pub async fn paginate_active(
        db: &DatabaseConnection,
        query: &PaginationQuery,
        is_specialty: Option<bool>,
    ) -> Result<PageResponse<Self>> {
        let mut select = Entity::find().filter(Column::DeletedAt.is_null());
        if let Some(is_specialty) = is_specialty {
            select = select.filter(Column::IsSpecialty.eq(is_specialty));
        }
        select = select.order_by_asc(Column::Name).order_by_asc(Column::Id);
        paginate_query(db, select, None, query).await
    }
}
