//! Queries del directorio: representantes.
//!
//! Solo consultas y scopes tipados; la creación/edición transaccional vive en
//! `services/directory/guardians.rs`.

pub use super::_entities::guardians::{ActiveModel, Column, Entity, Model};
use loco_rs::model::query::{PageResponse, PaginationQuery, fetch_page};
use loco_rs::prelude::*;
use sea_orm::entity::prelude::*;

use super::people;

pub type Guardians = Entity;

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
    /// Busca un representante activo (sin soft-delete) por id.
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

    /// Indica si la persona ya tiene un representante (activo o borrado): el
    /// `UNIQUE(person_id)` de la tabla no es parcial.
    ///
    /// # Errors
    ///
    /// Cuando falla la consulta.
    pub async fn exists_for_person(
        db: &impl ConnectionTrait,
        person_id: Uuid,
    ) -> ModelResult<bool> {
        Ok(Entity::find()
            .filter(Column::PersonId.eq(person_id))
            .one(db)
            .await?
            .is_some())
    }

    /// Busca un representante activo junto con su persona.
    ///
    /// # Errors
    ///
    /// Cuando no existe, está borrado o su persona no está disponible.
    pub async fn find_active_with_person(
        db: &impl ConnectionTrait,
        id: Uuid,
    ) -> ModelResult<(Self, people::Model)> {
        Entity::find_by_id(id)
            .filter(Column::DeletedAt.is_null())
            .find_also_related(people::Entity)
            .one(db)
            .await?
            .and_then(|(guardian, person)| person.map(|person| (guardian, person)))
            .ok_or(ModelError::EntityNotFound)
    }

    /// Busca el representante activo de una persona (a lo sumo uno por el
    /// `UNIQUE(person_id)`).
    ///
    /// # Errors
    ///
    /// Cuando falla la consulta.
    pub async fn find_active_by_person_id(
        db: &impl ConnectionTrait,
        person_id: Uuid,
    ) -> ModelResult<Option<Self>> {
        Ok(Entity::find()
            .filter(Column::PersonId.eq(person_id))
            .filter(Column::DeletedAt.is_null())
            .one(db)
            .await?)
    }

    /// Lista representantes activos con su persona, paginados.
    ///
    /// # Errors
    ///
    /// Cuando falla la consulta paginada.
    pub async fn paginate_active_with_person(
        db: &DatabaseConnection,
        query: &PaginationQuery,
    ) -> Result<PageResponse<(Self, Option<people::Model>)>> {
        Self::paginate_directory(db, query, None, None).await
    }

    /// Lista representantes activos con búsqueda libre por nombre, apellido o
    /// documento (normalizado cuando el término parece una cédula).
    ///
    /// `allowed_ids` restringe el listado al alcance del docente (representantes
    /// vinculados a estudiantes de sus cursos).
    ///
    /// # Errors
    ///
    /// Cuando falla la consulta paginada.
    pub async fn paginate_directory(
        db: &DatabaseConnection,
        query: &PaginationQuery,
        q: Option<&str>,
        allowed_ids: Option<&[Uuid]>,
    ) -> Result<PageResponse<(Self, Option<people::Model>)>> {
        let mut select = Entity::find()
            .filter(Column::DeletedAt.is_null())
            .find_also_related(people::Entity);
        if let Some(allowed_ids) = allowed_ids {
            select = select.filter(Column::Id.is_in(allowed_ids.to_vec()));
        }
        if let Some(term) = q.map(str::trim).filter(|term| !term.is_empty()) {
            let normalized = people::normalize_document(
                super::_entities::sea_orm_active_enums::DocumentType::V,
                term,
            );
            let pattern = format!("%{term}%");
            let mut condition = sea_orm::Condition::any()
                .add(people::Column::FirstNames.ilike(pattern.clone()))
                .add(people::Column::LastNames.ilike(pattern.clone()))
                .add(people::Column::DocumentNumber.ilike(pattern));
            if normalized.len() >= 5 {
                condition = condition.add(people::Column::DocumentNumber.eq(normalized));
            }
            select = select.filter(condition);
        }
        let select = select
            .order_by_desc(Column::CreatedAt)
            .order_by_desc(Column::Id);
        fetch_page(db, select, query).await
    }
}
