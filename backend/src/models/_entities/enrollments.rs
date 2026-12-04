
use super::sea_orm_active_enums::EnrollmentStatus;
use sea_orm::entity::prelude::*;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel, Serialize, Deserialize)]
#[sea_orm(table_name = "enrollments")]
pub struct Model {
    #[sea_orm(
        primary_key,
        auto_increment = false,
        unique_key = "ux_enrollments_id_student"
    )]
    pub id: Uuid,
    #[sea_orm(unique_key = "ux_enrollments_id_student")]
    pub student_id: Uuid,
    pub school_year_id: Uuid,
    #[sea_orm(unique_key = "ux_enrollments_id_course")]
    pub course_id: Uuid,
    pub status: EnrollmentStatus,
    pub enrollment_date: Date,
    pub withdrawal_date: Option<Date>,
    pub created_at: DateTimeWithTimeZone,
    pub updated_at: DateTimeWithTimeZone,
    pub deleted_at: Option<DateTimeWithTimeZone>,
}

#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {
    #[sea_orm(has_many = "super::annual_subject_results::Entity")]
    AnnualSubjectResults,
    #[sea_orm(
        belongs_to = "super::courses::Entity",
        from = "(Column::CourseId, Column::SchoolYearId)",
        to = "(super::courses::Column::Id, super::courses::Column::SchoolYearId)",
        on_update = "NoAction",
        on_delete = "Restrict"
    )]
    Courses,
    #[sea_orm(has_many = "super::student_evaluation_grades::Entity")]
    StudentEvaluationGrades,
    #[sea_orm(
        belongs_to = "super::students::Entity",
        from = "Column::StudentId",
        to = "super::students::Column::Id",
        on_update = "NoAction",
        on_delete = "Restrict"
    )]
    Students,
    #[sea_orm(has_many = "super::term_subject_results::Entity")]
    TermSubjectResults,
}

impl Related<super::annual_subject_results::Entity> for Entity {
    fn to() -> RelationDef {
        Relation::AnnualSubjectResults.def()
    }
}

impl Related<super::courses::Entity> for Entity {
    fn to() -> RelationDef {
        Relation::Courses.def()
    }
}

impl Related<super::student_evaluation_grades::Entity> for Entity {
    fn to() -> RelationDef {
        Relation::StudentEvaluationGrades.def()
    }
}

impl Related<super::students::Entity> for Entity {
    fn to() -> RelationDef {
        Relation::Students.def()
    }
}

impl Related<super::term_subject_results::Entity> for Entity {
    fn to() -> RelationDef {
        Relation::TermSubjectResults.def()
    }
}
