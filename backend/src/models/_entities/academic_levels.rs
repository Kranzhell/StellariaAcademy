
use super::sea_orm_active_enums::AcademicStage;
use super::sea_orm_active_enums::GradingRegimeType;
use sea_orm::entity::prelude::*;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel, Serialize, Deserialize)]
#[sea_orm(table_name = "academic_levels")]
pub struct Model {
    #[sea_orm(primary_key, auto_increment = false)]
    pub id: Uuid,
    #[sea_orm(unique_key = "ux_academic_levels_stage_level")]
    pub level_number: i16,
    pub name: String,
    #[sea_orm(unique_key = "ux_academic_levels_stage_level")]
    pub stage: AcademicStage,
    pub grading_regime: GradingRegimeType,
    pub is_active: bool,
    pub stage_order: i16,
    pub created_at: DateTimeWithTimeZone,
    pub updated_at: DateTimeWithTimeZone,
}

#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {
    #[sea_orm(has_many = "super::courses::Entity")]
    Courses,
}

impl Related<super::courses::Entity> for Entity {
    fn to() -> RelationDef {
        Relation::Courses.def()
    }
}
