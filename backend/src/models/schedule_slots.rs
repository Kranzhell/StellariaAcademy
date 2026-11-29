//! Queries de horarios: bloques semanales.
//!
//! Solo consultas y scopes tipados. La validación transaccional anti-solape
//! (con `FOR UPDATE` sobre las filas padre) vive en
//! `services/scheduling/slots.rs`; aquí solo se leen candidatos y se filtra
//! por visibilidad del docente.

pub use super::_entities::schedule_slots::{ActiveModel, Column, Entity, Model, Relation};
use loco_rs::model::query::{PageResponse, PaginationQuery, fetch_page};
use loco_rs::prelude::*;
use sea_orm::entity::prelude::*;
use sea_orm::{JoinType, QuerySelect};

pub type ScheduleSlots = Entity;

/// Filtros de listado de bloques horarios.
#[derive(Debug, Default, Clone, Copy)]
pub struct SlotFilters {
    pub school_year_id: Option<Uuid>,
    pub term_id: Option<Uuid>,
    pub course_id: Option<Uuid>,
    pub teacher_employee_id: Option<Uuid>,
    pub day_of_week: Option<i16>,
}

/// Restricción de visibilidad de un docente autenticado.
///
/// Un bloque es visible si su materia está entre las asignaciones directas
/// activas (`course_subject_ids`) o si su curso está entre las secciones donde
/// el docente es guía (`course_ids`). La segunda vía es de solo lectura.
#[derive(Debug, Default, Clone)]
pub struct SlotVisibility {
    pub course_subject_ids: Vec<Uuid>,
    pub course_ids: Vec<Uuid>,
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
    /// Busca un bloque activo (sin soft-delete) por id.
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

    /// Lista bloques activos paginados, con filtros y visibilidad opcional.
    ///
    /// `q` busca por materia, nivel/sección del curso o docente. Todos los
    /// joins son `LEFT JOIN` para no descartar bloques con relaciones ausentes.
    ///
    /// # Errors
    ///
    /// Cuando falla la consulta paginada.
    pub async fn paginate_active(
        db: &DatabaseConnection,
        query: &PaginationQuery,
        filters: &SlotFilters,
        q: Option<&str>,
        visibility: Option<&SlotVisibility>,
    ) -> Result<PageResponse<Self>> {
        let mut select = Entity::find().filter(Column::DeletedAt.is_null());
        if let Some(term) = q.map(str::trim).filter(|term| !term.is_empty()) {
            let pattern = format!("%{}%", term.to_lowercase());
            select = select
                // Materia: schedule_slots → course_subjects → subjects.
                .join(JoinType::LeftJoin, Relation::CourseSubjects.def())
                .join(
                    JoinType::LeftJoin,
                    super::_entities::course_subjects::Relation::Subjects.def(),
                )
                // Nivel/sección: schedule_slots → courses → academic_levels.
                .join(JoinType::LeftJoin, Relation::Courses.def())
                .join(
                    JoinType::LeftJoin,
                    super::_entities::courses::Relation::AcademicLevels.def(),
                )
                // Docente: schedule_slots → teacher_assignments → employees → people.
                .join(JoinType::LeftJoin, Relation::TeacherAssignments.def())
                .join(
                    JoinType::LeftJoin,
                    super::_entities::teacher_assignments::Relation::Employees.def(),
                )
                .join(
                    JoinType::LeftJoin,
                    super::_entities::employees::Relation::People.def(),
                )
                .filter(
                    Condition::any()
                        .add(super::_entities::subjects::Column::Name.ilike(pattern.clone()))
                        .add(super::_entities::academic_levels::Column::Name.ilike(pattern.clone()))
                        .add(super::_entities::courses::Column::Section.ilike(pattern.clone()))
                        .add(super::_entities::people::Column::FirstNames.ilike(pattern.clone()))
                        .add(super::_entities::people::Column::LastNames.ilike(pattern.clone()))
                        .add(super::_entities::employees::Column::EmployeeCode.ilike(pattern)),
                );
        }
        if let Some(school_year_id) = filters.school_year_id {
            select = select.filter(Column::SchoolYearId.eq(school_year_id));
        }
        if let Some(term_id) = filters.term_id {
            select = select.filter(Column::TermId.eq(term_id));
        }
        if let Some(course_id) = filters.course_id {
            select = select.filter(Column::CourseId.eq(course_id));
        }
        if let Some(teacher_employee_id) = filters.teacher_employee_id {
            select = select.filter(Column::TeacherEmployeeId.eq(teacher_employee_id));
        }
        if let Some(day_of_week) = filters.day_of_week {
            select = select.filter(Column::DayOfWeek.eq(day_of_week));
        }
        if let Some(visibility) = visibility {
            if visibility.course_subject_ids.is_empty() && visibility.course_ids.is_empty() {
                // Sin asignaciones ni secciones guiadas: nada visible.
                select = select.filter(Column::Id.is_null());
            } else {
                let mut condition = Condition::any();
                if !visibility.course_subject_ids.is_empty() {
                    condition = condition
                        .add(Column::CourseSubjectId.is_in(visibility.course_subject_ids.clone()));
                }
                if !visibility.course_ids.is_empty() {
                    condition =
                        condition.add(Column::CourseId.is_in(visibility.course_ids.clone()));
                }
                select = select.filter(condition);
            }
        }
        select = select
            .order_by_asc(Column::DayOfWeek)
            .order_by_asc(Column::StartsAt)
            .order_by_asc(Column::Id);
        fetch_page(db, select, query).await
    }

    /// Lista los bloques activos de un año y día que podrían solaparse con un
    /// bloque nuevo o editado (mismo curso o docente).
    ///
    /// La semántica de `term_id` (un bloque anual solapa con cualquier lapso)
    /// se resuelve en el servicio, que además aplica la intersección de
    /// franjas.
    ///
    /// # Errors
    ///
    /// Cuando falla la consulta.
    pub async fn list_overlap_candidates(
        db: &impl ConnectionTrait,
        school_year_id: Uuid,
        day_of_week: i16,
        course_id: Uuid,
        teacher_employee_id: Uuid,
        exclude_id: Option<Uuid>,
    ) -> ModelResult<Vec<Self>> {
        let condition = Condition::any()
            .add(Column::CourseId.eq(course_id))
            .add(Column::TeacherEmployeeId.eq(teacher_employee_id));
        let mut select = Entity::find()
            .filter(Column::DeletedAt.is_null())
            .filter(Column::SchoolYearId.eq(school_year_id))
            .filter(Column::DayOfWeek.eq(day_of_week))
            .filter(condition);
        if let Some(exclude_id) = exclude_id {
            select = select.filter(Column::Id.ne(exclude_id));
        }
        Ok(select.all(db).await?)
    }

    /// Aplica soft-delete a todos los bloques activos de un curso.
    ///
    /// Se usa al borrar lógicamente un curso para no dejar horarios huérfanos
    /// que sigan bloqueando aulas o docentes en los chequeos de solape.
    ///
    /// # Errors
    ///
    /// Cuando falla la actualización masiva.
    pub async fn soft_delete_for_course(
        db: &impl ConnectionTrait,
        course_id: Uuid,
        now: sea_orm::entity::prelude::DateTimeWithTimeZone,
    ) -> ModelResult<u64> {
        let result = Entity::update_many()
            .col_expr(Column::DeletedAt, sea_orm::sea_query::Expr::value(now))
            .col_expr(Column::UpdatedAt, sea_orm::sea_query::Expr::value(now))
            .filter(Column::CourseId.eq(course_id))
            .filter(Column::DeletedAt.is_null())
            .exec(db)
            .await?;
        Ok(result.rows_affected)
    }

    /// Aplica soft-delete a los bloques activos de una materia de curso.
    ///
    /// Evita que los horarios de una materia retirada del pensum sigan
    /// bloqueando docentes en los chequeos de solape.
    ///
    /// # Errors
    ///
    /// Cuando falla la actualización masiva.
    pub async fn soft_delete_for_course_subject(
        db: &impl ConnectionTrait,
        course_subject_id: Uuid,
        now: sea_orm::entity::prelude::DateTimeWithTimeZone,
    ) -> ModelResult<u64> {
        let result = Entity::update_many()
            .col_expr(Column::DeletedAt, sea_orm::sea_query::Expr::value(now))
            .col_expr(Column::UpdatedAt, sea_orm::sea_query::Expr::value(now))
            .filter(Column::CourseSubjectId.eq(course_subject_id))
            .filter(Column::DeletedAt.is_null())
            .exec(db)
            .await?;
        Ok(result.rows_affected)
    }
}
