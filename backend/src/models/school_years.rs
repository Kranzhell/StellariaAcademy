//! Queries del calendario: años escolares.
//!
//! Solo consultas y scopes tipados. La orquestación transaccional (crear año +
//! lapsos, transiciones de estado) vive en `services/academic_calendar/`.

pub use super::_entities::school_years::{ActiveModel, Column, Entity, Model};
use loco_rs::model::query::{PageResponse, PaginationQuery, paginate as paginate_query};
use loco_rs::prelude::*;
use sea_orm::entity::prelude::*;

pub type SchoolYears = Entity;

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
    /// Busca un año escolar por id.
    ///
    /// # Errors
    ///
    /// Cuando no existe o falla la consulta.
    pub async fn find_by_uuid(db: &DatabaseConnection, id: Uuid) -> ModelResult<Self> {
        Entity::find_by_id(id)
            .one(db)
            .await?
            .ok_or(ModelError::EntityNotFound)
    }

    /// Busca por `code` (`2026-2027`).
    ///
    /// # Errors
    ///
    /// Cuando falla la consulta.
    pub async fn find_by_code(db: &DatabaseConnection, code: &str) -> ModelResult<Option<Self>> {
        Ok(Entity::find().filter(Column::Code.eq(code)).one(db).await?)
    }

    /// Devuelve el año en estado `active`, excluyendo opcionalmente un id.
    ///
    /// # Errors
    ///
    /// Cuando falla la consulta.
    pub async fn find_active_excluding(
        db: &DatabaseConnection,
        excluded: Option<Uuid>,
    ) -> ModelResult<Option<Self>> {
        let mut query = Entity::find().filter(
            Column::Status.eq(super::_entities::sea_orm_active_enums::SchoolYearStatus::Active),
        );
        if let Some(id) = excluded {
            query = query.filter(Column::Id.ne(id));
        }
        Ok(query.one(db).await?)
    }

    /// Devuelve un año no cerrado cuyo rango se solape con `[start, end]`.
    ///
    /// Condición de solape: `existing.start < new.end AND existing.end > new.start`.
    ///
    /// # Errors
    ///
    /// Cuando falla la consulta.
    pub async fn find_overlapping(
        db: &DatabaseConnection,
        start: chrono::NaiveDate,
        end: chrono::NaiveDate,
        excluded: Option<Uuid>,
    ) -> ModelResult<Option<Self>> {
        let mut query = Entity::find()
            .filter(
                Column::Status.ne(super::_entities::sea_orm_active_enums::SchoolYearStatus::Closed),
            )
            .filter(Column::StartDate.lt(end))
            .filter(Column::EndDate.gt(start));
        if let Some(id) = excluded {
            query = query.filter(Column::Id.ne(id));
        }
        Ok(query.one(db).await?)
    }

    /// Devuelve el año escolar inmediatamente anterior a `before` por fecha de
    /// inicio, sin importar su estado: los años cerrados conservan el pensum
    /// histórico que heredan las secciones nuevas.
    ///
    /// # Errors
    ///
    /// Cuando falla la consulta.
    pub async fn find_immediately_previous(
        db: &impl ConnectionTrait,
        before: chrono::NaiveDate,
    ) -> ModelResult<Option<Self>> {
        Ok(Entity::find()
            .filter(Column::StartDate.lt(before))
            .order_by_desc(Column::StartDate)
            .one(db)
            .await?)
    }

    /// Lista años escolares paginados, del más reciente al más antiguo.
    ///
    /// # Errors
    ///
    /// Cuando falla la consulta paginada.
    pub async fn paginate(
        db: &DatabaseConnection,
        query: &PaginationQuery,
        status: Option<super::_entities::sea_orm_active_enums::SchoolYearStatus>,
    ) -> Result<PageResponse<Self>> {
        let mut select = Entity::find();
        if let Some(status) = status {
            select = select.filter(Column::Status.eq(status));
        }
        let select = select.order_by_desc(Column::StartDate);
        paginate_query(db, select, None, query).await
    }
}

// implement your write-oriented logic here
impl ActiveModel {}

// implement your custom finders, selectors oriented logic here
impl Entity {}
