
pub use super::_entities::enrollments::{ActiveModel, Column, Entity, Model};
use loco_rs::model::query::{PageResponse, PaginationQuery, fetch_page};
use loco_rs::prelude::*;
use sea_orm::entity::prelude::*;
use sea_orm::{Condition, JoinType, QuerySelect};

use super::_entities::sea_orm_active_enums::EnrollmentStatus;

pub type Enrollments = Entity;

pub const REPORTABLE_STATUSES: [EnrollmentStatus; 4] = [
    EnrollmentStatus::Active,
    EnrollmentStatus::Promoted,
    EnrollmentStatus::Repeating,
    EnrollmentStatus::Graduated,
];

#[must_use]
pub fn reportable_status_condition() -> Condition {
    Condition::any()
        .add(Column::Status.eq(EnrollmentStatus::Active))
        .add(Column::Status.eq(EnrollmentStatus::Promoted))
        .add(Column::Status.eq(EnrollmentStatus::Repeating))
        .add(Column::Status.eq(EnrollmentStatus::Graduated))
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
    pub async fn find_live_by_id(db: &impl ConnectionTrait, id: Uuid) -> ModelResult<Self> {
        Entity::find_by_id(id)
            .filter(Column::DeletedAt.is_null())
            .one(db)
            .await?
            .ok_or(ModelError::EntityNotFound)
    }

    #[allow(clippy::too_many_arguments)]
    pub async fn paginate_live(
        db: &DatabaseConnection,
        query: &PaginationQuery,
        student_id: Option<Uuid>,
        school_year_id: Option<Uuid>,
        course_id: Option<Uuid>,
        status: Option<EnrollmentStatus>,
        q: Option<&str>,
        visible_course_ids: Option<&[Uuid]>,
    ) -> Result<PageResponse<Self>> {
        let mut select = Entity::find().filter(Column::DeletedAt.is_null());
        if let Some(term) = q.map(str::trim).filter(|term| !term.is_empty()) {
            let pattern = format!("%{}%", term.to_lowercase());
            select = select
                .join(
                    JoinType::LeftJoin,
                    super::_entities::enrollments::Relation::Students.def(),
                )
                .join(
                    JoinType::LeftJoin,
                    super::_entities::students::Relation::People.def(),
                )
                .filter(
                    Condition::any()
                        .add(super::_entities::people::Column::FirstNames.ilike(pattern.clone()))
                        .add(super::_entities::people::Column::LastNames.ilike(pattern.clone()))
                        .add(
                            super::_entities::people::Column::DocumentNumber.ilike(pattern.clone()),
                        )
                        .add(super::_entities::students::Column::StudentCode.ilike(pattern)),
                );
        }
        if let Some(student_id) = student_id {
            select = select.filter(Column::StudentId.eq(student_id));
        }
        if let Some(school_year_id) = school_year_id {
            select = select.filter(Column::SchoolYearId.eq(school_year_id));
        }
        if let Some(course_id) = course_id {
            select = select.filter(Column::CourseId.eq(course_id));
        }
        if let Some(status) = status {
            select = select.filter(Column::Status.eq(status));
        }
        if let Some(visible_course_ids) = visible_course_ids {
            select = select.filter(Column::CourseId.is_in(visible_course_ids.to_vec()));
        }
        select = select
            .order_by_desc(Column::CreatedAt)
            .order_by_desc(Column::Id);
        fetch_page(db, select, query).await
    }

    pub async fn count_active_in_course(
        db: &impl ConnectionTrait,
        course_id: Uuid,
    ) -> ModelResult<u64> {
        Entity::find()
            .filter(Column::CourseId.eq(course_id))
            .filter(Column::DeletedAt.is_null())
            .filter(Column::Status.eq(EnrollmentStatus::Active))
            .count(db)
            .await
            .map_err(ModelError::from)
    }

    pub async fn count_reportable_in_course(
        db: &impl ConnectionTrait,
        course_id: Uuid,
    ) -> ModelResult<u64> {
        Entity::find()
            .filter(Column::CourseId.eq(course_id))
            .filter(Column::DeletedAt.is_null())
            .filter(reportable_status_condition())
            .count(db)
            .await
            .map_err(ModelError::from)
    }

    pub async fn find_current_for_student_in_year(
        db: &impl ConnectionTrait,
        student_id: Uuid,
        school_year_id: Uuid,
        excluded: Option<Uuid>,
    ) -> ModelResult<Option<Self>> {
        let mut query = Entity::find()
            .filter(Column::StudentId.eq(student_id))
            .filter(Column::SchoolYearId.eq(school_year_id))
            .filter(Column::DeletedAt.is_null())
            .filter(
                Condition::any()
                    .add(Column::Status.eq(EnrollmentStatus::Active))
                    .add(Column::Status.eq(EnrollmentStatus::Promoted)),
            );
        if let Some(excluded) = excluded {
            query = query.filter(Column::Id.ne(excluded));
        }
        Ok(query.one(db).await?)
    }

    pub async fn find_any_live_for_student_in_year(
        db: &impl ConnectionTrait,
        student_id: Uuid,
        school_year_id: Uuid,
    ) -> ModelResult<Option<Self>> {
        Entity::find()
            .filter(Column::StudentId.eq(student_id))
            .filter(Column::SchoolYearId.eq(school_year_id))
            .filter(Column::DeletedAt.is_null())
            .filter(reportable_status_condition())
            .one(db)
            .await
            .map_err(ModelError::from)
    }

    pub async fn list_active_for_course_with_student(
        db: &impl ConnectionTrait,
        course_id: Uuid,
        offset: Option<u64>,
        limit: Option<u64>,
    ) -> ModelResult<Vec<(Self, super::students::Model, super::people::Model)>> {
        let mut select = Entity::find()
            .filter(Column::CourseId.eq(course_id))
            .filter(Column::DeletedAt.is_null())
            .filter(Column::Status.eq(EnrollmentStatus::Active))
            .find_also_related(super::students::Entity)
            .and_also_related(super::people::Entity)
            .order_by_asc(super::people::Column::LastNames)
            .order_by_asc(super::people::Column::FirstNames)
            .order_by_asc(Column::Id);
        if let Some(offset) = offset {
            select = select.offset(offset);
        }
        if let Some(limit) = limit {
            select = select.limit(limit);
        }
        let rows = select.all(db).await?;
        Ok(rows
            .into_iter()
            .filter_map(|(enrollment, student, person)| Some((enrollment, student?, person?)))
            .collect())
    }

    pub async fn list_reportable_for_course_with_student(
        db: &impl ConnectionTrait,
        course_id: Uuid,
        offset: Option<u64>,
        limit: Option<u64>,
    ) -> ModelResult<Vec<(Self, super::students::Model, super::people::Model)>> {
        let mut select = Entity::find()
            .filter(Column::CourseId.eq(course_id))
            .filter(Column::DeletedAt.is_null())
            .filter(reportable_status_condition())
            .find_also_related(super::students::Entity)
            .and_also_related(super::people::Entity)
            .order_by_asc(super::people::Column::LastNames)
            .order_by_asc(super::people::Column::FirstNames)
            .order_by_asc(Column::Id);
        if let Some(offset) = offset {
            select = select.offset(offset);
        }
        if let Some(limit) = limit {
            select = select.limit(limit);
        }
        let rows = select.all(db).await?;
        Ok(rows
            .into_iter()
            .filter_map(|(enrollment, student, person)| Some((enrollment, student?, person?)))
            .collect())
    }

    pub async fn find_active_for_student_in_course(
        db: &impl ConnectionTrait,
        student_id: Uuid,
        course_id: Uuid,
        excluded: Option<Uuid>,
    ) -> ModelResult<Option<Self>> {
        let mut query = Entity::find()
            .filter(Column::StudentId.eq(student_id))
            .filter(Column::CourseId.eq(course_id))
            .filter(Column::DeletedAt.is_null())
            .filter(Column::Status.eq(EnrollmentStatus::Active));
        if let Some(excluded) = excluded {
            query = query.filter(Column::Id.ne(excluded));
        }
        Ok(query.one(db).await?)
    }
}
