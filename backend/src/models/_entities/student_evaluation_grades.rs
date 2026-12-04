
use super::sea_orm_active_enums::DescriptiveProgressType;
use super::sea_orm_active_enums::QualitativeEbra;
use sea_orm::entity::prelude::*;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel, Serialize, Deserialize)]
#[sea_orm(table_name = "student_evaluation_grades")]
pub struct Model {
    #[sea_orm(primary_key, auto_increment = false)]
    pub id: Uuid,
    pub enrollment_id: Uuid,
    pub course_subject_id: Uuid,
    pub evaluation_id: Uuid,
    pub graded_by_employee_id: Option<Uuid>,
    #[sea_orm(column_type = "Decimal(Some((4, 2)))", nullable)]
    pub quantitative_grade: Option<Decimal>,
    pub qualitative_ebra: Option<QualitativeEbra>,
    pub descriptive_progress: Option<DescriptiveProgressType>,
    #[sea_orm(column_type = "Text", nullable)]
    pub observation: Option<String>,
    pub graded_at: DateTimeWithTimeZone,
    pub voided_at: Option<DateTimeWithTimeZone>,
    pub voided_by_employee_id: Option<Uuid>,
    #[sea_orm(column_type = "Text", nullable)]
    pub void_reason: Option<String>,
    pub supersedes_grade_id: Option<Uuid>,
}

#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {
    #[sea_orm(
        belongs_to = "super::employees::Entity",
        from = "Column::GradedByEmployeeId",
        to = "super::employees::Column::Id",
        on_update = "NoAction",
        on_delete = "Restrict"
    )]
    Employees2,
    #[sea_orm(
        belongs_to = "super::employees::Entity",
        from = "Column::VoidedByEmployeeId",
        to = "super::employees::Column::Id",
        on_update = "NoAction",
        on_delete = "Restrict"
    )]
    Employees1,
    #[sea_orm(
        belongs_to = "super::enrollments::Entity",
        from = "Column::EnrollmentId",
        to = "super::enrollments::Column::Id",
        on_update = "NoAction",
        on_delete = "Restrict"
    )]
    Enrollments,
    #[sea_orm(
        belongs_to = "super::evaluations::Entity",
        from = "(Column::EvaluationId, Column::CourseSubjectId)",
        to = "(super::evaluations::Column::Id, super::evaluations::Column::CourseSubjectId)",
        on_update = "NoAction",
        on_delete = "Restrict"
    )]
    Evaluations,
    #[sea_orm(
        belongs_to = "Entity",
        from = "Column::SupersedesGradeId",
        to = "Column::Id",
        on_update = "NoAction",
        on_delete = "Restrict"
    )]
    SelfRef,
}

impl Related<super::enrollments::Entity> for Entity {
    fn to() -> RelationDef {
        Relation::Enrollments.def()
    }
}

impl Related<super::evaluations::Entity> for Entity {
    fn to() -> RelationDef {
        Relation::Evaluations.def()
    }
}
