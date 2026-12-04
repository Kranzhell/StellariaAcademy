
use super::sea_orm_active_enums::EvaluationStatus;
use sea_orm::entity::prelude::*;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel, Serialize, Deserialize)]
#[sea_orm(table_name = "evaluations")]
pub struct Model {
    #[sea_orm(
        primary_key,
        auto_increment = false,
        unique_key = "ux_evaluations_id_course_subject"
    )]
    pub id: Uuid,
    #[sea_orm(unique_key = "ux_evaluations_id_course_subject")]
    pub course_subject_id: Uuid,
    pub term_id: Uuid,
    pub teacher_assignment_id: Option<Uuid>,
    pub evaluation_number: i32,
    pub title: String,
    #[sea_orm(column_type = "Text", nullable)]
    pub description: Option<String>,
    pub status: EvaluationStatus,
    #[sea_orm(column_type = "Decimal(Some((5, 2)))", nullable)]
    pub weight_percentage: Option<Decimal>,
    pub due_on: Option<Date>,
    pub created_by_employee_id: Option<Uuid>,
    pub published_at: Option<DateTimeWithTimeZone>,
    pub closed_at: Option<DateTimeWithTimeZone>,
    pub created_at: DateTimeWithTimeZone,
    pub updated_at: DateTimeWithTimeZone,
    pub deleted_at: Option<DateTimeWithTimeZone>,
}

#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {
    #[sea_orm(
        belongs_to = "super::academic_terms::Entity",
        from = "Column::TermId",
        to = "super::academic_terms::Column::Id",
        on_update = "NoAction",
        on_delete = "Restrict"
    )]
    AcademicTerms,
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
        from = "Column::CreatedByEmployeeId",
        to = "super::employees::Column::Id",
        on_update = "NoAction",
        on_delete = "Restrict"
    )]
    Employees,
    #[sea_orm(has_many = "super::student_evaluation_grades::Entity")]
    StudentEvaluationGrades,
    #[sea_orm(
        belongs_to = "super::teacher_assignments::Entity",
        from = "Column::TeacherAssignmentId",
        to = "super::teacher_assignments::Column::Id",
        on_update = "NoAction",
        on_delete = "Restrict"
    )]
    TeacherAssignments2,
    #[sea_orm(
        belongs_to = "super::teacher_assignments::Entity",
        from = "(Column::TeacherAssignmentId, Column::CourseSubjectId)",
        to = "(super::teacher_assignments::Column::Id, super::teacher_assignments::Column::CourseSubjectId)",
        on_update = "NoAction",
        on_delete = "Restrict"
    )]
    TeacherAssignments1,
}

impl Related<super::academic_terms::Entity> for Entity {
    fn to() -> RelationDef {
        Relation::AcademicTerms.def()
    }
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

impl Related<super::student_evaluation_grades::Entity> for Entity {
    fn to() -> RelationDef {
        Relation::StudentEvaluationGrades.def()
    }
}
