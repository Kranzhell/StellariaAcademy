//! Queries de matrículas: materias de un curso.
//!
//! Solo consultas y scopes tipados. La auto-asignación del Docente de Aula al
//! agregar una materia regular vive en `services/enrollments/course_subjects.rs`.

pub use super::_entities::course_subjects::{ActiveModel, Column, Entity, Model};
use loco_rs::model::query::{PageResponse, PaginationQuery, fetch_page};
use loco_rs::prelude::*;
use sea_orm::{
    QuerySelect,
    entity::prelude::*,
    sea_query::{CaseStatement, Expr},
};

use super::courses;
use super::subjects;

pub type CourseSubjects = Entity;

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
    /// Nombre que debe verse en pantalla para esta materia de curso.
    ///
    /// Si el año ya se cerró, `subject_name_snapshot` conserva el nombre que
    /// tenía el catálogo en ese momento y gana sobre un renombrado posterior.
    /// Mientras el año sigue abierto se usa directamente el catálogo.
    #[must_use]
    pub fn display_name(&self, subject: &subjects::Model) -> String {
        self.subject_name_snapshot
            .clone()
            .unwrap_or_else(|| subject.name.clone())
    }

    /// Busca una materia de curso activa (sin soft-delete) por id.
    ///
    /// # Errors
    ///
    /// Cuando no existe o está borrada.
    pub async fn find_active_by_id(db: &impl ConnectionTrait, id: Uuid) -> ModelResult<Self> {
        Entity::find_by_id(id)
            .filter(Column::DeletedAt.is_null())
            .one(db)
            .await?
            .ok_or(ModelError::EntityNotFound)
    }

    /// Busca una materia de curso activa dentro de un curso concreto.
    ///
    /// # Errors
    ///
    /// Cuando no existe, está borrada o pertenece a otro curso.
    pub async fn find_active_in_course(
        db: &impl ConnectionTrait,
        course_id: Uuid,
        course_subject_id: Uuid,
    ) -> ModelResult<Self> {
        Entity::find_by_id(course_subject_id)
            .filter(Column::CourseId.eq(course_id))
            .filter(Column::DeletedAt.is_null())
            .one(db)
            .await?
            .ok_or(ModelError::EntityNotFound)
    }

    /// Busca la materia activa de un curso por `subject_id`.
    ///
    /// La usan la propagación y la herencia de pensum entre secciones, donde
    /// el identificador relevante es la materia del catálogo y no la fila de
    /// `course_subjects` de una sección concreta.
    ///
    /// # Errors
    ///
    /// Cuando falla la consulta.
    pub async fn find_active_in_course_by_subject(
        db: &impl ConnectionTrait,
        course_id: Uuid,
        subject_id: Uuid,
    ) -> ModelResult<Option<Self>> {
        Ok(Entity::find()
            .filter(Column::CourseId.eq(course_id))
            .filter(Column::SubjectId.eq(subject_id))
            .filter(Column::DeletedAt.is_null())
            .one(db)
            .await?)
    }

    /// Lista las materias activas de un curso con su materia, paginadas.
    ///
    /// # Errors
    ///
    /// Cuando falla la consulta paginada.
    pub async fn paginate_active_for_course(
        db: &DatabaseConnection,
        course_id: Uuid,
        query: &PaginationQuery,
    ) -> Result<PageResponse<(Self, Option<subjects::Model>)>> {
        let select = Entity::find()
            .filter(Column::CourseId.eq(course_id))
            .filter(Column::DeletedAt.is_null())
            .find_also_related(subjects::Entity)
            .order_by_asc(Column::ReportCardOrder)
            .order_by_asc(Column::CreatedAt)
            .order_by_asc(Column::Id);
        fetch_page(db, select, query).await
    }

    /// Lista todas las materias activas de un curso junto con su materia.
    ///
    /// Se usa en la auto-asignación del Docente de Aula (pocas filas por curso)
    /// y para el borrado lógico en cascada del curso.
    ///
    /// # Errors
    ///
    /// Cuando falla la consulta.
    pub async fn list_active_for_course(
        db: &impl ConnectionTrait,
        course_id: Uuid,
    ) -> ModelResult<Vec<(Self, subjects::Model)>> {
        let rows = Entity::find()
            .filter(Column::CourseId.eq(course_id))
            .filter(Column::DeletedAt.is_null())
            .find_also_related(subjects::Entity)
            .order_by_asc(Column::Id)
            .all(db)
            .await?;
        Ok(rows
            .into_iter()
            .filter_map(|(course_subject, subject)| {
                subject.map(|subject| (course_subject, subject))
            })
            .collect())
    }

    /// Lista las materias activas de un curso que son regulares
    /// (`subjects.is_specialty = false`).
    ///
    /// # Errors
    ///
    /// Cuando falla la consulta.
    pub async fn list_active_regular_for_course(
        db: &impl ConnectionTrait,
        course_id: Uuid,
    ) -> ModelResult<Vec<Self>> {
        let rows = Entity::find()
            .filter(Column::CourseId.eq(course_id))
            .filter(Column::DeletedAt.is_null())
            .find_also_related(subjects::Entity)
            .order_by_asc(Column::Id)
            .all(db)
            .await?;
        Ok(rows
            .into_iter()
            .filter(|(_, subject)| {
                subject
                    .as_ref()
                    .is_some_and(|subject| !subject.is_specialty)
            })
            .map(|(course_subject, _)| course_subject)
            .collect())
    }

    /// Lista las materias activas de todos los cursos de un año escolar, junto
    /// con su curso.
    ///
    /// # Errors
    ///
    /// Cuando falla la consulta.
    pub async fn list_active_for_school_year(
        db: &impl ConnectionTrait,
        school_year_id: Uuid,
    ) -> ModelResult<Vec<(Self, Option<courses::Model>)>> {
        Ok(Entity::find()
            .filter(Column::DeletedAt.is_null())
            .find_also_related(courses::Entity)
            .filter(courses::Column::SchoolYearId.eq(school_year_id))
            .filter(courses::Column::DeletedAt.is_null())
            .order_by_asc(Column::ReportCardOrder)
            .order_by_asc(Column::Id)
            .all(db)
            .await?)
    }

    /// Lista materias activas por id junto con su curso. Conserva el orden de
    /// `report_card_order`.
    ///
    /// # Errors
    ///
    /// Cuando falla la consulta.
    pub async fn list_active_by_ids(
        db: &impl ConnectionTrait,
        ids: &[Uuid],
    ) -> ModelResult<Vec<(Self, Option<courses::Model>)>> {
        if ids.is_empty() {
            return Ok(Vec::new());
        }
        Ok(Entity::find()
            .filter(Column::Id.is_in(ids.to_vec()))
            .filter(Column::DeletedAt.is_null())
            .find_also_related(courses::Entity)
            .filter(courses::Column::DeletedAt.is_null())
            .order_by_asc(Column::ReportCardOrder)
            .order_by_asc(Column::Id)
            .all(db)
            .await?)
    }

    /// Lista las materias activas de un conjunto de cursos, junto con su curso.
    ///
    /// # Errors
    ///
    /// Cuando falla la consulta.
    pub async fn list_active_for_courses(
        db: &impl ConnectionTrait,
        course_ids: &[Uuid],
    ) -> ModelResult<Vec<(Self, Option<courses::Model>)>> {
        if course_ids.is_empty() {
            return Ok(Vec::new());
        }
        Ok(Entity::find()
            .filter(Column::CourseId.is_in(course_ids.to_vec()))
            .filter(Column::DeletedAt.is_null())
            .find_also_related(courses::Entity)
            .filter(courses::Column::DeletedAt.is_null())
            .order_by_asc(Column::ReportCardOrder)
            .order_by_asc(Column::Id)
            .all(db)
            .await?)
    }
}

/// Congela en `subject_name_snapshot` el nombre vigente del catálogo para todas
/// las materias activas del año. Se invoca dentro de la transacción de cierre:
/// desde ese instante, lecturas históricas (planilla, boletín, auditoría) deben
/// usar el snapshot en vez del catálogo, que puede renombrarse después.
///
/// Una sola sentencia `UPDATE` con `CASE` por id; sin SQL crudo y sin N+1 de
/// escrituras.
///
/// # Errors
///
/// Cuando falla alguna consulta o la actualización.
pub(crate) async fn freeze_subject_names_for_year(
    db: &impl ConnectionTrait,
    school_year_id: Uuid,
) -> ModelResult<usize> {
    let course_ids: Vec<Uuid> = courses::Entity::find()
        .select_only()
        .column(courses::Column::Id)
        .filter(courses::Column::SchoolYearId.eq(school_year_id))
        .filter(courses::Column::DeletedAt.is_null())
        .into_tuple()
        .all(db)
        .await?;
    if course_ids.is_empty() {
        return Ok(0);
    }

    let pairs: Vec<(Uuid, String)> = Entity::find()
        .filter(Column::CourseId.is_in(course_ids))
        .filter(Column::DeletedAt.is_null())
        .find_also_related(subjects::Entity)
        .all(db)
        .await?
        .into_iter()
        .filter_map(|(course_subject, subject)| {
            subject.map(|subject| (course_subject.id, subject.name))
        })
        .collect();
    if pairs.is_empty() {
        return Ok(0);
    }

    let mut case = CaseStatement::new();
    for (id, name) in &pairs {
        case = case.case(Column::Id.eq(*id), Expr::value(name.clone()));
    }
    case = case.finally(Expr::col(Column::SubjectNameSnapshot));

    let affected = Entity::update_many()
        .col_expr(Column::SubjectNameSnapshot, case.into())
        .filter(Column::Id.is_in(pairs.iter().map(|(id, _)| *id).collect::<Vec<_>>()))
        .exec(db)
        .await?
        .rows_affected;
    Ok(usize::try_from(affected).unwrap_or(0))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn display_name_prefiere_el_snapshot_y_cae_al_catalogo() {
        let now: DateTimeWithTimeZone = chrono::Utc::now().into();
        let subject = subjects::Model {
            id: Uuid::from_u128(1),
            code: None,
            name: "Nombre actual".to_owned(),
            is_specialty: false,
            report_card_order: None,
            created_at: now,
            updated_at: now,
            deleted_at: None,
            applies_to_preschool: false,
            applies_to_primary: true,
        };
        let mut course_subject = Model {
            id: Uuid::from_u128(2),
            course_id: Uuid::from_u128(3),
            subject_id: subject.id,
            weekly_hours: 4,
            report_card_order: None,
            subject_name_snapshot: None,
            created_at: now,
            updated_at: now,
            deleted_at: None,
        };

        assert_eq!(course_subject.display_name(&subject), "Nombre actual");
        course_subject.subject_name_snapshot = Some("Nombre congelado".to_owned());
        assert_eq!(course_subject.display_name(&subject), "Nombre congelado");
    }
}
