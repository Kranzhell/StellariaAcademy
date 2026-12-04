
use super::sea_orm_active_enums::TeacherAssignmentRole;
use super::sea_orm_active_enums::TeacherAssignmentStatus;
use sea_orm::entity::prelude::*;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel, Serialize, Deserialize)]
#[sea_orm(table_name = "teacher_assignments")]
pub struct Model {
    #[sea_orm(
        primary_key,
        auto_increment = false,
        unique_key = "ux_teacher_assignments_id_course_subject"
    )]
    pub id: Uuid,
    #[sea_orm(unique_key = "ux_teacher_assignments_id_course_subject")]
    pub course_subject_id: Uuid,
    #[sea_orm(unique_key = "ux_teacher_assignments_id_employee_course_subject")]
    pub employee_id: Uuid,
    pub role: TeacherAssignmentRole,
    pub status: TeacherAssignmentStatus,
    pub valid_from: Option<Date>,
    pub valid_until: Option<Date>,
    #[sea_orm(column_type = "Decimal(Some((5, 2)))")]
    pub workload_percentage: Decimal,
    pub created_at: DateTimeWithTimeZone,
    pub updated_at: DateTimeWithTimeZone,
    pub deleted_at: Option<DateTimeWithTimeZone>,
}

#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {
    #[sea_orm(
        belongs_to = "super::course_subjects::Entity",
        from = "Column::CourseSubjectId",
        to = "super::course_subjects::Column::Id",
        on_update = "NoAction",
        on_delete = "Restrict"
    )]
    CourseSubjects,
    #[sea_orm(
        belongs_to = "super::employees::Entity",
        from = "Column::EmployeeId",
        to = "super::employees::Column::Id",
        on_update = "NoAction",
        on_delete = "Restrict"
    )]
    Employees,
    #[sea_orm(has_many = "super::schedule_slots::Entity")]
    ScheduleSlots,
}

impl Related<super::course_subjects::Entity> for Entity {
    fn to() -> RelationDef {
        Relation::CourseSubjects.def()
    }
}

impl Related<super::employees::Entity> for Entity {
    fn to() -> RelationDef {
        Relation::Employees.def()
    }
}

impl Related<super::schedule_slots::Entity> for Entity {
    fn to() -> RelationDef {
        Relation::ScheduleSlots.def()
    }
}
