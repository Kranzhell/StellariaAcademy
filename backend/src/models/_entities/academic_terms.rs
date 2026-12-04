
use sea_orm::entity::prelude::*;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel, Serialize, Deserialize)]
#[sea_orm(table_name = "academic_terms")]
pub struct Model {
    #[sea_orm(
        primary_key,
        auto_increment = false,
        unique_key = "ux_academic_terms_id_school_year"
    )]
    pub id: Uuid,
    #[sea_orm(unique_key = "ux_academic_terms_id_school_year")]
    pub school_year_id: Uuid,
    #[sea_orm(unique_key = "ux_academic_terms_year_number")]
    pub term_number: i16,
    pub name: Option<String>,
    pub start_date: Date,
    pub end_date: Date,
    pub is_open: bool,
    pub force_open: bool,
    pub created_at: DateTimeWithTimeZone,
    pub updated_at: DateTimeWithTimeZone,
}

#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {
    #[sea_orm(has_many = "super::evaluations::Entity")]
    Evaluations,
    #[sea_orm(
        belongs_to = "super::school_years::Entity",
        from = "Column::SchoolYearId",
        to = "super::school_years::Column::Id",
        on_update = "NoAction",
        on_delete = "Restrict"
    )]
    SchoolYears,
    #[sea_orm(has_many = "super::term_subject_results::Entity")]
    TermSubjectResults,
}

impl Related<super::evaluations::Entity> for Entity {
    fn to() -> RelationDef {
        Relation::Evaluations.def()
    }
}

impl Related<super::school_years::Entity> for Entity {
    fn to() -> RelationDef {
        Relation::SchoolYears.def()
    }
}

impl Related<super::term_subject_results::Entity> for Entity {
    fn to() -> RelationDef {
        Relation::TermSubjectResults.def()
    }
}
