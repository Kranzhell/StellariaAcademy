
use super::sea_orm_active_enums::QualitativeEbra;
use sea_orm::entity::prelude::*;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel, Serialize, Deserialize)]
#[sea_orm(table_name = "term_subject_results")]
pub struct Model {
    #[sea_orm(primary_key, auto_increment = false)]
    pub id: Uuid,
    #[sea_orm(unique_key = "ux_term_subject_results")]
    pub enrollment_id: Uuid,
    #[sea_orm(unique_key = "ux_term_subject_results")]
    pub course_subject_id: Uuid,
    #[sea_orm(unique_key = "ux_term_subject_results")]
    pub term_id: Uuid,
    #[sea_orm(column_type = "Decimal(Some((4, 2)))", nullable)]
    pub quantitative_final: Option<Decimal>,
    pub qualitative_ebra: Option<QualitativeEbra>,
    #[sea_orm(column_type = "Text", nullable)]
    pub descriptive_summary: Option<String>,
    pub calculated_at: DateTimeWithTimeZone,
    pub closed_at: Option<DateTimeWithTimeZone>,
    pub closed_by_employee_id: Option<Uuid>,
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
        from = "Column::ClosedByEmployeeId",
        to = "super::employees::Column::Id",
        on_update = "NoAction",
        on_delete = "Restrict"
    )]
    Employees,
    #[sea_orm(
        belongs_to = "super::enrollments::Entity",
        from = "Column::EnrollmentId",
        to = "super::enrollments::Column::Id",
        on_update = "NoAction",
        on_delete = "Restrict"
    )]
    Enrollments,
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

impl Related<super::enrollments::Entity> for Entity {
    fn to() -> RelationDef {
        Relation::Enrollments.def()
    }
}
