
use sea_orm::entity::prelude::*;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel, Serialize, Deserialize)]
#[sea_orm(table_name = "courses")]
pub struct Model {
    #[sea_orm(
        primary_key,
        auto_increment = false,
        unique_key = "ux_courses_id_school_year"
    )]
    pub id: Uuid,
    #[sea_orm(unique_key = "ux_courses_id_school_year")]
    pub school_year_id: Uuid,
    pub academic_level_id: Uuid,
    pub section: String,
    pub homeroom_teacher_id: Option<Uuid>,
    pub max_capacity: i32,
    pub created_at: DateTimeWithTimeZone,
    pub updated_at: DateTimeWithTimeZone,
    pub deleted_at: Option<DateTimeWithTimeZone>,
    pub assistant_teacher_id: Option<Uuid>,
    pub substitute_teacher_id: Option<Uuid>,
}

#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {
    #[sea_orm(
        belongs_to = "super::academic_levels::Entity",
        from = "Column::AcademicLevelId",
        to = "super::academic_levels::Column::Id",
        on_update = "NoAction",
        on_delete = "Restrict"
    )]
    AcademicLevels,
    #[sea_orm(has_many = "super::course_subjects::Entity")]
    CourseSubjects,
    #[sea_orm(
        belongs_to = "super::employees::Entity",
        from = "Column::AssistantTeacherId",
        to = "super::employees::Column::Id",
        on_update = "NoAction",
        on_delete = "Restrict"
    )]
    Employees3,
    #[sea_orm(
        belongs_to = "super::employees::Entity",
        from = "Column::HomeroomTeacherId",
        to = "super::employees::Column::Id",
        on_update = "NoAction",
        on_delete = "Restrict"
    )]
    Employees2,
    #[sea_orm(
        belongs_to = "super::employees::Entity",
        from = "Column::SubstituteTeacherId",
        to = "super::employees::Column::Id",
        on_update = "NoAction",
        on_delete = "Restrict"
    )]
    Employees1,
    #[sea_orm(has_many = "super::enrollments::Entity")]
    Enrollments,
    #[sea_orm(has_many = "super::schedule_slots::Entity")]
    ScheduleSlots,
    #[sea_orm(
        belongs_to = "super::school_years::Entity",
        from = "Column::SchoolYearId",
        to = "super::school_years::Column::Id",
        on_update = "NoAction",
        on_delete = "Restrict"
    )]
    SchoolYears,
}

impl Related<super::academic_levels::Entity> for Entity {
    fn to() -> RelationDef {
        Relation::AcademicLevels.def()
    }
}

impl Related<super::course_subjects::Entity> for Entity {
    fn to() -> RelationDef {
        Relation::CourseSubjects.def()
    }
}

impl Related<super::enrollments::Entity> for Entity {
    fn to() -> RelationDef {
        Relation::Enrollments.def()
    }
}

impl Related<super::schedule_slots::Entity> for Entity {
    fn to() -> RelationDef {
        Relation::ScheduleSlots.def()
    }
}

impl Related<super::school_years::Entity> for Entity {
    fn to() -> RelationDef {
        Relation::SchoolYears.def()
    }
}
