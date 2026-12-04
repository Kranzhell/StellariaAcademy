
use super::sea_orm_active_enums::EmployeeType;
use sea_orm::entity::prelude::*;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel, Serialize, Deserialize)]
#[sea_orm(table_name = "employees")]
pub struct Model {
    #[sea_orm(primary_key, auto_increment = false)]
    pub id: Uuid,
    #[sea_orm(unique)]
    pub person_id: Uuid,
    pub employee_code: Option<String>,
    pub employee_type: EmployeeType,
    pub position: Option<String>,
    pub specialty: Option<String>,
    pub hired_on: Option<Date>,
    pub ended_on: Option<Date>,
    pub created_at: DateTimeWithTimeZone,
    pub updated_at: DateTimeWithTimeZone,
    pub deleted_at: Option<DateTimeWithTimeZone>,
}

#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {
    #[sea_orm(has_many = "super::academic_audit_logs::Entity")]
    AcademicAuditLogs,
    #[sea_orm(has_many = "super::annual_subject_results::Entity")]
    AnnualSubjectResults,
    #[sea_orm(has_many = "super::evaluations::Entity")]
    Evaluations,
    #[sea_orm(
        belongs_to = "super::people::Entity",
        from = "Column::PersonId",
        to = "super::people::Column::Id",
        on_update = "NoAction",
        on_delete = "Restrict"
    )]
    People,
    #[sea_orm(has_many = "super::teacher_assignments::Entity")]
    TeacherAssignments,
    #[sea_orm(has_many = "super::term_subject_results::Entity")]
    TermSubjectResults,
    #[sea_orm(has_one = "super::users::Entity")]
    Users,
}

impl Related<super::academic_audit_logs::Entity> for Entity {
    fn to() -> RelationDef {
        Relation::AcademicAuditLogs.def()
    }
}

impl Related<super::annual_subject_results::Entity> for Entity {
    fn to() -> RelationDef {
        Relation::AnnualSubjectResults.def()
    }
}

impl Related<super::evaluations::Entity> for Entity {
    fn to() -> RelationDef {
        Relation::Evaluations.def()
    }
}

impl Related<super::people::Entity> for Entity {
    fn to() -> RelationDef {
        Relation::People.def()
    }
}

impl Related<super::teacher_assignments::Entity> for Entity {
    fn to() -> RelationDef {
        Relation::TeacherAssignments.def()
    }
}

impl Related<super::term_subject_results::Entity> for Entity {
    fn to() -> RelationDef {
        Relation::TermSubjectResults.def()
    }
}

impl Related<super::users::Entity> for Entity {
    fn to() -> RelationDef {
        Relation::Users.def()
    }
}
