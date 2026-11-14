//! Queries del calendario: lapsos académicos.

pub use super::_entities::academic_terms::{ActiveModel, Column, Entity, Model};
use loco_rs::prelude::*;
use sea_orm::{entity::prelude::*, sea_query::Expr};

pub type AcademicTerms = Entity;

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
    /// Lista los lapsos de un año por `term_number`.
    ///
    /// # Errors
    ///
    /// Cuando falla la consulta.
    pub async fn list_by_year(db: &DatabaseConnection, year_id: Uuid) -> ModelResult<Vec<Self>> {
        Ok(Entity::find()
            .filter(Column::SchoolYearId.eq(year_id))
            .order_by_asc(Column::TermNumber)
            .all(db)
            .await?)
    }

    /// Busca un lapso dentro de un año escolar concreto.
    ///
    /// # Errors
    ///
    /// Cuando no existe, no pertenece al año o falla la consulta.
    pub async fn find_in_year(
        db: &DatabaseConnection,
        year_id: Uuid,
        term_id: Uuid,
    ) -> ModelResult<Self> {
        Entity::find_by_id(term_id)
            .filter(Column::SchoolYearId.eq(year_id))
            .one(db)
            .await?
            .ok_or(ModelError::EntityNotFound)
    }

    /// Devuelve otro lapso del año que se solape con `[start, end]`.
    ///
    /// # Errors
    ///
    /// Cuando falla la consulta.
    pub async fn find_overlapping_in_year(
        db: &DatabaseConnection,
        year_id: Uuid,
        start: chrono::NaiveDate,
        end: chrono::NaiveDate,
        excluded: Option<Uuid>,
    ) -> ModelResult<Option<Self>> {
        let mut query = Entity::find()
            .filter(Column::SchoolYearId.eq(year_id))
            .filter(Column::StartDate.lt(end))
            .filter(Column::EndDate.gt(start));
        if let Some(id) = excluded {
            query = query.filter(Column::Id.ne(id));
        }
        Ok(query.one(db).await?)
    }

    /// Cierra todos los lapsos abiertos del año (`is_open`/`force_open` false).
    ///
    /// # Errors
    ///
    /// Cuando falla la actualización.
    pub async fn close_open_in_year(db: &impl ConnectionTrait, year_id: Uuid) -> ModelResult<u64> {
        let result = Entity::update_many()
            .col_expr(Column::IsOpen, Expr::value(false))
            .col_expr(Column::ForceOpen, Expr::value(false))
            .filter(Column::SchoolYearId.eq(year_id))
            .filter(Column::IsOpen.eq(true))
            .exec(db)
            .await?;
        Ok(result.rows_affected)
    }
}

// implement your write-oriented logic here
impl ActiveModel {}

// implement your custom finders, selectors oriented logic here
impl Entity {}
