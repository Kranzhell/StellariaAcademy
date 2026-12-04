
pub use super::_entities::students::{ActiveModel, Column, Entity, Model};
use loco_rs::model::query::{PageResponse, PaginationQuery, fetch_page};
use loco_rs::prelude::*;
use sea_orm::entity::prelude::*;

use super::people;

pub type Students = Entity;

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
    pub async fn find_active_by_id(db: &impl ConnectionTrait, id: Uuid) -> ModelResult<Self> {
        Entity::find_by_id(id)
            .filter(Column::DeletedAt.is_null())
            .one(db)
            .await?
            .ok_or(ModelError::EntityNotFound)
    }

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

    pub async fn find_active_with_person(
        db: &impl ConnectionTrait,
        id: Uuid,
    ) -> ModelResult<(Self, people::Model)> {
        Entity::find_by_id(id)
            .filter(Column::DeletedAt.is_null())
            .find_also_related(people::Entity)
            .one(db)
            .await?
            .and_then(|(student, person)| person.map(|person| (student, person)))
            .ok_or(ModelError::EntityNotFound)
    }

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

    pub async fn next_available_student_code(db: &impl ConnectionTrait) -> ModelResult<String> {
        let codes: Vec<Option<String>> = Entity::find()
            .select_only()
            .column(Column::StudentCode)
            .filter(Column::DeletedAt.is_null())
            .filter(Column::StudentCode.is_not_null())
            .into_tuple()
            .all(db)
            .await?;
        let next = codes
            .into_iter()
            .flatten()
            .filter_map(|code| {
                let digits = code.strip_prefix("EST-")?;
                if digits.len() != 4 || !digits.bytes().all(|byte| byte.is_ascii_digit()) {
                    return None;
                }
                digits.parse::<u64>().ok()
            })
            .max()
            .unwrap_or(0)
            + 1;
        Ok(format!("EST-{next:04}"))
    }

    pub async fn paginate_active_with_person(
        db: &DatabaseConnection,
        query: &PaginationQuery,
    ) -> Result<PageResponse<(Self, Option<people::Model>)>> {
        Self::paginate_directory(db, query, None, None, None).await
    }

    pub async fn paginate_directory(
        db: &DatabaseConnection,
        query: &PaginationQuery,
        q: Option<&str>,
        normalized_document: Option<&str>,
        allowed_ids: Option<&[Uuid]>,
    ) -> Result<PageResponse<(Self, Option<people::Model>)>> {
        let mut select = Entity::find()
            .filter(Column::DeletedAt.is_null())
            .find_also_related(people::Entity);
        if let Some(allowed_ids) = allowed_ids {
            select = select.filter(Column::Id.is_in(allowed_ids.to_vec()));
        }
        if let Some(term) = q.map(str::trim).filter(|term| !term.is_empty()) {
            let pattern = format!("%{term}%");
            let mut condition = sea_orm::Condition::any()
                .add(people::Column::FirstNames.ilike(pattern.clone()))
                .add(people::Column::LastNames.ilike(pattern.clone()))
                .add(people::Column::DocumentNumber.ilike(pattern.clone()))
                .add(Column::StudentCode.ilike(pattern));
            if let Some(normalized) = normalized_document {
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
