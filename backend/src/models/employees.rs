//! Queries del directorio: empleados.
//!
//! Solo consultas y scopes tipados; la creación/edición transaccional vive en
//! `services/directory/employees.rs`.

pub use super::_entities::employees::{ActiveModel, Column, Entity, Model};
use loco_rs::model::query::{PageResponse, PaginationQuery, fetch_page};
use loco_rs::prelude::*;
use sea_orm::entity::prelude::*;

use super::_entities::sea_orm_active_enums::{DocumentType, EmployeeType};
use super::people;

pub type Employees = Entity;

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
    /// Indica si la persona ya tiene un empleado (activo o borrado): el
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

    /// Busca un empleado activo junto con su persona.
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
            .and_then(|(employee, person)| person.map(|person| (employee, person)))
            .ok_or(ModelError::EntityNotFound)
    }

    /// Busca el empleado activo de una persona (a lo sumo uno por el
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

    /// Director activo del plantel (el primero por antigüedad), para el
    /// resumen final del boletín.
    ///
    /// # Errors
    ///
    /// Cuando falla la consulta.
    pub async fn find_active_director(db: &impl ConnectionTrait) -> ModelResult<Option<Self>> {
        Ok(Entity::find()
            .filter(Column::DeletedAt.is_null())
            .filter(Column::EmployeeType.eq(EmployeeType::Director))
            .order_by_asc(Column::CreatedAt)
            .order_by_asc(Column::Id)
            .one(db)
            .await?)
    }

    /// Lista empleados activos con su persona, paginados y filtrables por
    /// `employee_type`.
    ///
    /// # Errors
    ///
    /// Cuando falla la consulta paginada.
    pub async fn paginate_active_with_person(
        db: &DatabaseConnection,
        query: &PaginationQuery,
        employee_type: Option<EmployeeType>,
    ) -> Result<PageResponse<(Self, Option<people::Model>)>> {
        Self::paginate_directory(db, query, employee_type, None).await
    }

    /// Igual que [`Self::paginate_active_with_person`] con búsqueda libre por
    /// nombre, apellido, documento, código de empleado, cargo o especialidad.
    ///
    /// # Errors
    ///
    /// Cuando falla la consulta paginada.
    pub async fn paginate_directory(
        db: &DatabaseConnection,
        query: &PaginationQuery,
        employee_type: Option<EmployeeType>,
        q: Option<&str>,
    ) -> Result<PageResponse<(Self, Option<people::Model>)>> {
        let mut select = Entity::find()
            .filter(Column::DeletedAt.is_null())
            .find_also_related(people::Entity);
        if let Some(employee_type) = employee_type {
            select = select.filter(Column::EmployeeType.eq(employee_type));
        }
        if let Some(term) = q.map(str::trim).filter(|term| !term.is_empty()) {
            let normalized = people::normalize_document(DocumentType::V, term);
            let pattern = format!("%{term}%");
            let mut condition = sea_orm::Condition::any()
                .add(people::Column::FirstNames.ilike(pattern.clone()))
                .add(people::Column::LastNames.ilike(pattern.clone()))
                .add(people::Column::DocumentNumber.ilike(pattern.clone()))
                .add(Column::EmployeeCode.ilike(pattern.clone()))
                .add(Column::Position.ilike(pattern.clone()))
                .add(Column::Specialty.ilike(pattern));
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
