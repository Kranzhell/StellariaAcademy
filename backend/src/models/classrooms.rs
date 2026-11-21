//! Queries de horarios: aulas.
//!
//! Solo consultas y scopes tipados. El CRUD y la traducción de índices únicos
//! viven en `services/scheduling/classrooms.rs`.

pub use super::_entities::classrooms::{ActiveModel, Column, Entity, Model};
use loco_rs::model::query::{PageResponse, PaginationQuery, paginate as paginate_query};
use loco_rs::prelude::*;
use sea_orm::entity::prelude::*;

pub type Classrooms = Entity;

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
    /// Busca un aula activa (sin soft-delete) por id.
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

    /// Lista aulas activas paginadas (`page`/`page_size`), con búsqueda
    /// parcial por código o nombre (`q`).
    ///
    /// # Errors
    ///
    /// Cuando falla la consulta paginada.
    pub async fn paginate_active(
        db: &DatabaseConnection,
        query: &PaginationQuery,
        q: Option<&str>,
    ) -> Result<PageResponse<Self>> {
        let mut select = Entity::find().filter(Column::DeletedAt.is_null());
        if let Some(term) = q.map(str::trim).filter(|term| !term.is_empty()) {
            let pattern = format!("%{}%", term.to_lowercase());
            select = select.filter(
                sea_orm::Condition::any()
                    .add(Column::Code.ilike(pattern.clone()))
                    .add(Column::Name.ilike(pattern)),
            );
        }
        let select = select
            .order_by_desc(Column::CreatedAt)
            .order_by_desc(Column::Id);
        paginate_query(db, select, None, query).await
    }
}
