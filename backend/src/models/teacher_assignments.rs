
pub use super::_entities::teacher_assignments::{ActiveModel, Column, Entity, Model};
use loco_rs::model::query::{PageResponse, PaginationQuery, fetch_page};
use loco_rs::prelude::*;
use sea_orm::entity::prelude::*;
use sea_orm::{Condition, JoinType, QuerySelect};

use super::_entities::sea_orm_active_enums::{TeacherAssignmentRole, TeacherAssignmentStatus};
use super::course_subjects;

pub type TeacherAssignments = Entity;

fn with_search_filter(select: Select<Entity>, q: Option<&str>) -> Select<Entity> {
    let Some(term) = q.map(str::trim).filter(|term| !term.is_empty()) else {
        return select;
    };
    let pattern = format!("%{}%", term.to_lowercase());
    select
        .join(
            JoinType::LeftJoin,
            super::_entities::teacher_assignments::Relation::Employees.def(),
        )
        .join(
            JoinType::LeftJoin,
            super::_entities::employees::Relation::People.def(),
        )
        .join(
            JoinType::LeftJoin,
            super::_entities::teacher_assignments::Relation::CourseSubjects.def(),
        )
        .join(
            JoinType::LeftJoin,
            super::_entities::course_subjects::Relation::Subjects.def(),
        )
        .filter(
            Condition::any()
                .add(super::_entities::people::Column::FirstNames.ilike(pattern.clone()))
                .add(super::_entities::people::Column::LastNames.ilike(pattern.clone()))
                .add(super::_entities::employees::Column::EmployeeCode.ilike(pattern.clone()))
                .add(super::_entities::subjects::Column::Name.ilike(pattern)),
        )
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

    pub async fn find_active_primary_for_course_subject(
        db: &impl ConnectionTrait,
        course_subject_id: Uuid,
    ) -> ModelResult<Self> {
        Entity::find()
            .filter(Column::CourseSubjectId.eq(course_subject_id))
            .filter(Column::Status.eq(TeacherAssignmentStatus::Active))
            .filter(Column::Role.eq(TeacherAssignmentRole::Primary))
            .filter(Column::DeletedAt.is_null())
            .one(db)
            .await?
            .ok_or(ModelError::EntityNotFound)
    }

    pub async fn paginate_live(
        db: &DatabaseConnection,
        query: &PaginationQuery,
        course_subject_id: Option<Uuid>,
        employee_id: Option<Uuid>,
        q: Option<&str>,
    ) -> Result<PageResponse<Self>> {
        let mut select = with_search_filter(Entity::find().filter(Column::DeletedAt.is_null()), q);
        if let Some(course_subject_id) = course_subject_id {
            select = select.filter(Column::CourseSubjectId.eq(course_subject_id));
        }
        if let Some(employee_id) = employee_id {
            select = select.filter(Column::EmployeeId.eq(employee_id));
        }
        select = select
            .order_by_desc(Column::CreatedAt)
            .order_by_desc(Column::Id);
        fetch_page(db, select, query).await
    }

    pub async fn list_active_primary_in_courses(
        db: &impl ConnectionTrait,
        course_subject_ids: &[Uuid],
        q: Option<&str>,
    ) -> ModelResult<Vec<Self>> {
        if course_subject_ids.is_empty() {
            return Ok(Vec::new());
        }
        let select = with_search_filter(Entity::find(), q)
            .filter(Column::CourseSubjectId.is_in(course_subject_ids.to_vec()))
            .filter(Column::DeletedAt.is_null())
            .filter(Column::Status.eq(TeacherAssignmentStatus::Active))
            .filter(Column::Role.eq(TeacherAssignmentRole::Primary))
            .order_by_asc(Column::CreatedAt)
            .order_by_asc(Column::Id);
        Ok(select.all(db).await?)
    }

    pub async fn list_active_primary_for_employee_in_course_subjects(
        db: &impl ConnectionTrait,
        employee_id: Uuid,
        course_subject_ids: &[Uuid],
    ) -> ModelResult<Vec<Self>> {
        if course_subject_ids.is_empty() {
            return Ok(Vec::new());
        }
        Ok(Entity::find()
            .filter(Column::EmployeeId.eq(employee_id))
            .filter(Column::CourseSubjectId.is_in(course_subject_ids.to_vec()))
            .filter(Column::DeletedAt.is_null())
            .filter(Column::Status.eq(TeacherAssignmentStatus::Active))
            .filter(Column::Role.eq(TeacherAssignmentRole::Primary))
            .order_by_asc(Column::Id)
            .all(db)
            .await?)
    }

    pub async fn has_active_primary(
        db: &impl ConnectionTrait,
        course_subject_id: Uuid,
    ) -> ModelResult<bool> {
        Ok(Entity::find()
            .filter(Column::CourseSubjectId.eq(course_subject_id))
            .filter(Column::DeletedAt.is_null())
            .filter(Column::Status.eq(TeacherAssignmentStatus::Active))
            .filter(Column::Role.eq(TeacherAssignmentRole::Primary))
            .one(db)
            .await?
            .is_some())
    }

    pub async fn list_active_primary_ids_in_course(
        db: &impl ConnectionTrait,
        course_id: Uuid,
    ) -> ModelResult<Vec<Uuid>> {
        let course_subject_ids: Vec<Uuid> = course_subjects::Entity::find()
            .select_only()
            .column(course_subjects::Column::Id)
            .filter(course_subjects::Column::CourseId.eq(course_id))
            .filter(course_subjects::Column::DeletedAt.is_null())
            .into_tuple()
            .all(db)
            .await?;
        if course_subject_ids.is_empty() {
            return Ok(Vec::new());
        }
        let rows = Entity::find()
            .filter(Column::CourseSubjectId.is_in(course_subject_ids))
            .filter(Column::DeletedAt.is_null())
            .filter(Column::Status.eq(TeacherAssignmentStatus::Active))
            .filter(Column::Role.eq(TeacherAssignmentRole::Primary))
            .all(db)
            .await?;
        Ok(rows.into_iter().map(|row| row.course_subject_id).collect())
    }

    pub async fn list_active_primary_for_employee_in_course(
        db: &impl ConnectionTrait,
        employee_id: Uuid,
        course_id: Uuid,
    ) -> ModelResult<Vec<Self>> {
        let course_subject_ids: Vec<Uuid> = course_subjects::Entity::find()
            .select_only()
            .column(course_subjects::Column::Id)
            .filter(course_subjects::Column::CourseId.eq(course_id))
            .filter(course_subjects::Column::DeletedAt.is_null())
            .into_tuple()
            .all(db)
            .await?;
        if course_subject_ids.is_empty() {
            return Ok(Vec::new());
        }
        Ok(Entity::find()
            .filter(Column::CourseSubjectId.is_in(course_subject_ids))
            .filter(Column::EmployeeId.eq(employee_id))
            .filter(Column::DeletedAt.is_null())
            .filter(Column::Status.eq(TeacherAssignmentStatus::Active))
            .filter(Column::Role.eq(TeacherAssignmentRole::Primary))
            .all(db)
            .await?)
    }

    pub async fn inactivate_primary_for_employee_in_course(
        db: &impl ConnectionTrait,
        employee_id: Uuid,
        course_id: Uuid,
        valid_until: chrono::NaiveDate,
        now: sea_orm::entity::prelude::DateTimeWithTimeZone,
    ) -> ModelResult<u64> {
        let rows =
            Self::list_active_primary_for_employee_in_course(db, employee_id, course_id).await?;
        let count = rows.len() as u64;
        for row in rows {
            let mut active: ActiveModel = row.into();
            active.status = sea_orm::ActiveValue::Set(TeacherAssignmentStatus::Inactive);
            active.valid_until = sea_orm::ActiveValue::Set(Some(valid_until));
            active.updated_at = sea_orm::ActiveValue::Set(now);
            active.update(db).await?;
        }
        Ok(count)
    }

    pub async fn inactivate_active_for_course_subject(
        db: &impl ConnectionTrait,
        course_subject_id: Uuid,
        valid_until: chrono::NaiveDate,
        now: sea_orm::entity::prelude::DateTimeWithTimeZone,
    ) -> ModelResult<u64> {
        let rows = Entity::find()
            .filter(Column::CourseSubjectId.eq(course_subject_id))
            .filter(Column::DeletedAt.is_null())
            .filter(Column::Status.eq(TeacherAssignmentStatus::Active))
            .all(db)
            .await?;
        let count = rows.len() as u64;
        for row in rows {
            let mut active: ActiveModel = row.into();
            active.status = sea_orm::ActiveValue::Set(TeacherAssignmentStatus::Inactive);
            active.valid_until = sea_orm::ActiveValue::Set(Some(valid_until));
            active.updated_at = sea_orm::ActiveValue::Set(now);
            active.update(db).await?;
        }
        Ok(count)
    }
}
