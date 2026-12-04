
pub use super::_entities::student_evaluation_grades::{ActiveModel, Column, Entity, Model};
use loco_rs::model::query::{PageResponse, PaginationQuery, fetch_page};
use loco_rs::prelude::*;
use sea_orm::{QueryOrder, entity::prelude::*};

use super::_entities::sea_orm_active_enums::EvaluationStatus;
use super::evaluations;

pub type StudentEvaluationGrades = Entity;

#[derive(Debug, Default, Clone, Copy)]
pub struct GradeFilters {
    pub evaluation_id: Option<Uuid>,
    pub enrollment_id: Option<Uuid>,
    pub term_id: Option<Uuid>,
    pub include_voided: bool,
}

#[async_trait::async_trait]
impl ActiveModelBehavior for ActiveModel {
    async fn before_save<C>(self, _db: &C, _insert: bool) -> std::result::Result<Self, DbErr>
    where
        C: ConnectionTrait,
    {
        Ok(self)
    }
}

impl Model {
    pub async fn find_any_by_id(db: &impl ConnectionTrait, id: Uuid) -> ModelResult<Self> {
        Entity::find_by_id(id)
            .one(db)
            .await?
            .ok_or(ModelError::EntityNotFound)
    }

    pub async fn find_current(
        db: &impl ConnectionTrait,
        evaluation_id: Uuid,
        enrollment_id: Uuid,
    ) -> ModelResult<Option<Self>> {
        Ok(Entity::find()
            .filter(Column::EvaluationId.eq(evaluation_id))
            .filter(Column::EnrollmentId.eq(enrollment_id))
            .filter(Column::VoidedAt.is_null())
            .one(db)
            .await?)
    }

    pub async fn paginate_for_evaluation(
        db: &DatabaseConnection,
        evaluation_id: Uuid,
        include_voided: bool,
        query: &PaginationQuery,
    ) -> Result<PageResponse<Self>> {
        let mut select = Entity::find().filter(Column::EvaluationId.eq(evaluation_id));
        if !include_voided {
            select = select.filter(Column::VoidedAt.is_null());
        }
        select = select
            .order_by_desc(Column::GradedAt)
            .order_by_desc(Column::Id);
        fetch_page(db, select, query).await
    }

    pub async fn paginate_for_course_subject(
        db: &DatabaseConnection,
        course_subject_id: Uuid,
        filters: &GradeFilters,
        query: &PaginationQuery,
    ) -> Result<PageResponse<(Self, Option<evaluations::Model>)>> {
        let mut select = Entity::find()
            .filter(Column::CourseSubjectId.eq(course_subject_id))
            .find_also_related(evaluations::Entity);
        if !filters.include_voided {
            select = select.filter(Column::VoidedAt.is_null());
        }
        if let Some(evaluation_id) = filters.evaluation_id {
            select = select.filter(Column::EvaluationId.eq(evaluation_id));
        }
        if let Some(enrollment_id) = filters.enrollment_id {
            select = select.filter(Column::EnrollmentId.eq(enrollment_id));
        }
        if let Some(term_id) = filters.term_id {
            select = select.filter(evaluations::Column::TermId.eq(term_id));
        }
        select = select
            .order_by_desc(Column::GradedAt)
            .order_by_desc(Column::Id);
        fetch_page(db, select, query).await
    }

    pub async fn list_valid_for_term(
        db: &impl ConnectionTrait,
        course_subject_id: Uuid,
        term_id: Uuid,
    ) -> ModelResult<Vec<(Self, evaluations::Model)>> {
        Self::list_valid_joined(db, course_subject_id, Some(term_id)).await
    }

    pub async fn list_valid_for_course_subject(
        db: &impl ConnectionTrait,
        course_subject_id: Uuid,
    ) -> ModelResult<Vec<(Self, evaluations::Model)>> {
        Self::list_valid_joined(db, course_subject_id, None).await
    }

    async fn list_valid_joined(
        db: &impl ConnectionTrait,
        course_subject_id: Uuid,
        term_id: Option<Uuid>,
    ) -> ModelResult<Vec<(Self, evaluations::Model)>> {
        let mut select = Entity::find()
            .filter(Column::CourseSubjectId.eq(course_subject_id))
            .filter(Column::VoidedAt.is_null())
            .find_also_related(evaluations::Entity)
            .filter(evaluations::Column::DeletedAt.is_null())
            .filter(
                evaluations::Column::Status
                    .is_in([EvaluationStatus::Published, EvaluationStatus::Closed]),
            );
        if let Some(term_id) = term_id {
            select = select.filter(evaluations::Column::TermId.eq(term_id));
        }
        let rows = select.all(db).await?;
        Ok(rows
            .into_iter()
            .filter_map(|(grade, evaluation)| evaluation.map(|evaluation| (grade, evaluation)))
            .collect())
    }

    pub async fn list_valid_for_course_subjects(
        db: &impl ConnectionTrait,
        course_subject_ids: &[Uuid],
    ) -> ModelResult<Vec<Self>> {
        if course_subject_ids.is_empty() {
            return Ok(Vec::new());
        }
        let rows = Entity::find()
            .filter(Column::CourseSubjectId.is_in(course_subject_ids.to_vec()))
            .filter(Column::VoidedAt.is_null())
            .find_also_related(evaluations::Entity)
            .filter(evaluations::Column::DeletedAt.is_null())
            .filter(
                evaluations::Column::Status
                    .is_in([EvaluationStatus::Published, EvaluationStatus::Closed]),
            )
            .all(db)
            .await?;
        Ok(rows.into_iter().map(|(grade, _)| grade).collect())
    }

    pub async fn exists_any(
        db: &impl ConnectionTrait,
        evaluation_id: Uuid,
        enrollment_id: Uuid,
    ) -> ModelResult<bool> {
        let count = Entity::find()
            .filter(Column::EvaluationId.eq(evaluation_id))
            .filter(Column::EnrollmentId.eq(enrollment_id))
            .count(db)
            .await?;
        Ok(count > 0)
    }

    pub async fn exists_for_enrollment(
        db: &impl ConnectionTrait,
        enrollment_id: Uuid,
    ) -> ModelResult<bool> {
        let count = Entity::find()
            .filter(Column::EnrollmentId.eq(enrollment_id))
            .count(db)
            .await?;
        Ok(count > 0)
    }
}
