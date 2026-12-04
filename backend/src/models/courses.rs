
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
    pub async fn find_active_by_id(db: &impl ConnectionTrait, id: Uuid) -> ModelResult<Self> {
        Entity::find_by_id(id)
            .filter(Column::DeletedAt.is_null())
            .one(db)
            .await?
            .ok_or(ModelError::EntityNotFound)
    }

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

    pub async fn paginate_active_with_level(
        db: &DatabaseConnection,
        query: &PaginationQuery,
        school_year_id: Option<Uuid>,
        academic_level_id: Option<Uuid>,
        homeroom_teacher_id: Option<Uuid>,
        q: Option<&str>,
        visible_course_ids: Option<&[Uuid]>,
    ) -> Result<PageResponse<(Self, Option<academic_levels::Model>)>> {
        let mut select = Entity::find()
            .filter(Column::DeletedAt.is_null())
            .find_also_related(academic_levels::Entity);
        if let Some(term) = q.map(str::trim).filter(|term| !term.is_empty()) {
            let pattern = format!("%{}%", term.to_lowercase());
            select = select.filter(
                sea_orm::Condition::any()
                    .add(academic_levels::Column::Name.ilike(pattern.clone()))
                    .add(Column::Section.ilike(pattern)),
            );
        }
        if let Some(school_year_id) = school_year_id {
            select = select.filter(Column::SchoolYearId.eq(school_year_id));
        }
        if let Some(academic_level_id) = academic_level_id {
            select = select.filter(Column::AcademicLevelId.eq(academic_level_id));
        }
        if let Some(homeroom_teacher_id) = homeroom_teacher_id {
            select = select.filter(Column::HomeroomTeacherId.eq(homeroom_teacher_id));
        }
        if let Some(visible_course_ids) = visible_course_ids {
            select = select.filter(Column::Id.is_in(visible_course_ids.to_vec()));
        }
        select = select
            .order_by_asc(academic_levels::Column::StageOrder)
            .order_by_asc(academic_levels::Column::LevelNumber)
            .order_by_asc(Column::Section)
            .order_by_asc(Column::Id);
        fetch_page(db, select, query).await
    }

    pub async fn list_active_for_year_and_level(
        db: &impl ConnectionTrait,
        school_year_id: Uuid,
        academic_level_id: Uuid,
    ) -> ModelResult<Vec<Self>> {
        Ok(Entity::find()
            .filter(Column::DeletedAt.is_null())
            .filter(Column::SchoolYearId.eq(school_year_id))
            .filter(Column::AcademicLevelId.eq(academic_level_id))
            .order_by_asc(Column::Id)
            .all(db)
            .await?)
    }

    pub async fn list_active_for_year(
        db: &impl ConnectionTrait,
        school_year_id: Uuid,
    ) -> ModelResult<Vec<Self>> {
        Ok(Entity::find()
            .filter(Column::DeletedAt.is_null())
            .filter(Column::SchoolYearId.eq(school_year_id))
            .order_by_asc(Column::Id)
            .all(db)
            .await?)
    }

    pub async fn lock_active_for_year_and_level(
        db: &impl ConnectionTrait,
        school_year_id: Uuid,
        academic_level_id: Uuid,
        excluded: Option<Uuid>,
    ) -> ModelResult<Vec<Self>> {
        let mut select = Entity::find()
            .filter(Column::DeletedAt.is_null())
            .filter(Column::SchoolYearId.eq(school_year_id))
            .filter(Column::AcademicLevelId.eq(academic_level_id));
        if let Some(excluded) = excluded {
            select = select.filter(Column::Id.ne(excluded));
        }
        Ok(select
            .order_by_asc(Column::Id)
            .lock_exclusive()
            .all(db)
            .await?)
    }
}
