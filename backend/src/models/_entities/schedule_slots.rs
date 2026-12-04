
use sea_orm::entity::prelude::*;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel, Serialize, Deserialize)]
#[sea_orm(table_name = "schedule_slots")]
pub struct Model {
    #[sea_orm(primary_key, auto_increment = false)]
    pub id: Uuid,
    pub school_year_id: Uuid,
    pub term_id: Option<Uuid>,
    pub course_id: Uuid,
    pub course_subject_id: Uuid,
    pub teacher_assignment_id: Uuid,
    pub teacher_employee_id: Uuid,
    pub classroom_id: Option<Uuid>,
    pub day_of_week: i16,
    pub starts_at: Time,
    pub ends_at: Time,
    pub created_at: DateTimeWithTimeZone,
    pub updated_at: DateTimeWithTimeZone,
    pub deleted_at: Option<DateTimeWithTimeZone>,
}

#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {
    #[sea_orm(
        belongs_to = "super::academic_terms::Entity",
        from = "(Column::TermId, Column::SchoolYearId)",
        to = "(super::academic_terms::Column::Id, super::academic_terms::Column::SchoolYearId)",
        on_update = "NoAction",
        on_delete = "Restrict"
    )]
    AcademicTerms2,
    #[sea_orm(
        belongs_to = "super::academic_terms::Entity",
        from = "Column::TermId",
        to = "super::academic_terms::Column::Id",
        on_update = "NoAction",
        on_delete = "Restrict"
    )]
    AcademicTerms1,
    #[sea_orm(
        belongs_to = "super::classrooms::Entity",
        from = "Column::ClassroomId",
        to = "super::classrooms::Column::Id",
        on_update = "NoAction",
        on_delete = "Restrict"
    )]
    Classrooms,
    #[sea_orm(
        belongs_to = "super::course_subjects::Entity",
        from = "(Column::CourseSubjectId, Column::CourseId)",
        to = "(super::course_subjects::Column::Id, super::course_subjects::Column::CourseId)",
        on_update = "NoAction",
        on_delete = "Restrict"
    )]
    CourseSubjects,
    #[sea_orm(
        belongs_to = "super::courses::Entity",
        from = "Column::CourseId",
        to = "super::courses::Column::Id",
        on_update = "NoAction",
        on_delete = "Restrict"
    )]
    Courses,
    #[sea_orm(
        belongs_to = "super::school_years::Entity",
        from = "Column::SchoolYearId",
        to = "super::school_years::Column::Id",
        on_update = "NoAction",
        on_delete = "Restrict"
    )]
    SchoolYears,
    #[sea_orm(
        belongs_to = "super::teacher_assignments::Entity",
        from = "(Column::TeacherAssignmentId, Column::TeacherEmployeeId, Column::CourseSubjectId)",
        to = "(super::teacher_assignments::Column::Id, super::teacher_assignments::Column::EmployeeId, super::teacher_assignments::Column::CourseSubjectId)",
        on_update = "NoAction",
        on_delete = "Restrict"
    )]
    TeacherAssignments,
}

impl Related<super::classrooms::Entity> for Entity {
    fn to() -> RelationDef {
        Relation::Classrooms.def()
    }
}

impl Related<super::course_subjects::Entity> for Entity {
    fn to() -> RelationDef {
        Relation::CourseSubjects.def()
    }
}

impl Related<super::courses::Entity> for Entity {
    fn to() -> RelationDef {
        Relation::Courses.def()
    }
}

impl Related<super::school_years::Entity> for Entity {
    fn to() -> RelationDef {
        Relation::SchoolYears.def()
    }
}

impl Related<super::teacher_assignments::Entity> for Entity {
    fn to() -> RelationDef {
        Relation::TeacherAssignments.def()
    }
}
