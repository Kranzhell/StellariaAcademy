//! Queries de matrículas: inscripciones de estudiantes en cursos.
//!
//! Solo consultas y scopes tipados. Las invariantes (año abierto, cupos,
//! unicidad de matrícula vigente y máquina de estados) viven en
//! `services/enrollments/enrollments.rs`.

pub use super::_entities::enrollments::{ActiveModel, Column, Entity, Model};
use loco_rs::model::query::{PageResponse, PaginationQuery, fetch_page};
use loco_rs::prelude::*;
use sea_orm::Condition;
use sea_orm::entity::prelude::*;

use super::_entities::sea_orm_active_enums::EnrollmentStatus;

pub type Enrollments = Entity;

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
    /// Busca una matrícula viva (sin soft-delete) por id.
    ///
    /// # Errors
    ///
    /// Cuando no existe o está borrada.
    pub async fn find_live_by_id(db: &impl ConnectionTrait, id: Uuid) -> ModelResult<Self> {
        Entity::find_by_id(id)
            .filter(Column::DeletedAt.is_null())
            .one(db)
            .await?
            .ok_or(ModelError::EntityNotFound)
    }

    /// Lista matrículas vivas paginadas, con filtros por estudiante, año,
    /// curso y estado.
    ///
    /// # Errors
    ///
    /// Cuando falla la consulta paginada.
    pub async fn paginate_live(
        db: &DatabaseConnection,
        query: &PaginationQuery,
        student_id: Option<Uuid>,
        school_year_id: Option<Uuid>,
        course_id: Option<Uuid>,
        status: Option<EnrollmentStatus>,
        visible_course_ids: Option<&[Uuid]>,
    ) -> Result<PageResponse<Self>> {
        let mut select = Entity::find().filter(Column::DeletedAt.is_null());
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

    /// Cuenta las matrículas activas de un curso (para el control de cupos).
    ///
    /// # Errors
    ///
    /// Cuando falla la consulta.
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

    /// Busca la matrícula vigente (`active` o `promoted`) de un estudiante en
    /// un año escolar, excluyendo opcionalmente una matrícula.
    ///
    /// # Errors
    ///
    /// Cuando falla la consulta.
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

    /// Busca la matrícula activa de un estudiante en un curso concreto.
    ///
    /// # Errors
    ///
    /// Cuando falla la consulta.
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
