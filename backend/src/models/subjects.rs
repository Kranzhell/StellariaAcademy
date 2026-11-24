//! Queries de matrículas: materias.
//!
//! Solo consultas y scopes tipados. La orquestación transaccional vive en
//! `services/enrollments/subjects.rs`. La escala de calificación **no** es un
//! campo de la materia: se deriva de la etapa del nivel del curso.

pub use super::_entities::subjects::{ActiveModel, Column, Entity, Model};
use loco_rs::model::query::{PageResponse, PaginationQuery, paginate as paginate_query};
use loco_rs::prelude::*;
use sea_orm::entity::prelude::*;

use super::_entities::sea_orm_active_enums::AcademicStage;

pub type Subjects = Entity;

/// Etapas activas por las que se puede filtrar el catálogo de materias.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SubjectStage {
    Preschool,
    Primary,
}

/// Etapas a las que aplica una materia.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StageFlags {
    pub preschool: bool,
    pub primary: bool,
}

impl StageFlags {
    /// Indica si la materia se dicta en la etapa dada.
    ///
    /// La variante `high_school` sigue en el ENUM generado pero está fuera de
    /// alcance (ADR-0021), así que ninguna materia aplica a esa etapa.
    #[must_use]
    pub fn applies_to(self, stage: AcademicStage) -> bool {
        match stage {
            AcademicStage::Preschool => self.preschool,
            AcademicStage::Primary => self.primary,
            AcademicStage::HighSchool => false,
        }
    }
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
    /// Busca una materia activa (sin soft-delete) por id.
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

    /// Etapas a las que aplica la materia.
    #[must_use]
    pub fn stage_flags(&self) -> StageFlags {
        StageFlags {
            preschool: self.applies_to_preschool,
            primary: self.applies_to_primary,
        }
    }

    /// Lista todas las materias activas, ordenadas por nombre.
    ///
    /// # Errors
    ///
    /// Cuando falla la consulta.
    pub async fn list_active(
        db: &impl ConnectionTrait,
        is_specialty: Option<bool>,
    ) -> ModelResult<Vec<Self>> {
        let mut select = Entity::find().filter(Column::DeletedAt.is_null());
        if let Some(is_specialty) = is_specialty {
            select = select.filter(Column::IsSpecialty.eq(is_specialty));
        }
        Ok(select
            .order_by_asc(Column::Name)
            .order_by_asc(Column::Id)
            .all(db)
            .await?)
    }

    /// Lista materias activas paginadas, con filtros por especialidad, etapa y
    /// búsqueda parcial por nombre o código (`q`).
    ///
    /// El filtro de etapa se resuelve en SQL sobre `applies_to_preschool` /
    /// `applies_to_primary`: el catálogo ya no codifica el alcance en `code`.
    ///
    /// # Errors
    ///
    /// Cuando falla la consulta paginada.
    pub async fn paginate_active(
        db: &DatabaseConnection,
        query: &PaginationQuery,
        is_specialty: Option<bool>,
        stage: Option<SubjectStage>,
        q: Option<&str>,
    ) -> Result<PageResponse<Self>> {
        let mut select = Entity::find().filter(Column::DeletedAt.is_null());
        if let Some(term) = q.map(str::trim).filter(|term| !term.is_empty()) {
            let pattern = format!("%{}%", term.to_lowercase());
            select = select.filter(
                sea_orm::Condition::any()
                    .add(Column::Name.ilike(pattern.clone()))
                    .add(Column::Code.ilike(pattern)),
            );
        }
        if let Some(is_specialty) = is_specialty {
            select = select.filter(Column::IsSpecialty.eq(is_specialty));
        }
        match stage {
            Some(SubjectStage::Preschool) => {
                select = select.filter(Column::AppliesToPreschool.eq(true));
            }
            Some(SubjectStage::Primary) => {
                select = select.filter(Column::AppliesToPrimary.eq(true));
            }
            None => {}
        }
        select = select.order_by_asc(Column::Name).order_by_asc(Column::Id);
        paginate_query(db, select, None, query).await
    }
}
