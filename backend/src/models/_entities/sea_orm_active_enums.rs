
use sea_orm::entity::prelude::*;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, EnumIter, DeriveActiveEnum, Copy, Serialize, Deserialize)]
#[sea_orm(rs_type = "Enum", db_type = "Enum", enum_name = "academic_stage")]
pub enum AcademicStage {
    #[sea_orm(string_value = "preschool")]
    Preschool,
    #[sea_orm(string_value = "primary")]
    Primary,
    #[sea_orm(string_value = "high_school")]
    HighSchool,
}
#[derive(Debug, Clone, PartialEq, Eq, EnumIter, DeriveActiveEnum, Copy, Serialize, Deserialize)]
#[sea_orm(rs_type = "Enum", db_type = "Enum", enum_name = "annual_result_status")]
pub enum AnnualResultStatus {
    #[sea_orm(string_value = "in_progress")]
    InProgress,
    #[sea_orm(string_value = "promoted")]
    Promoted,
    #[sea_orm(string_value = "passed")]
    Passed,
    #[sea_orm(string_value = "in_remediation")]
    InRemediation,
    #[sea_orm(string_value = "passed_remediation")]
    PassedRemediation,
    #[sea_orm(string_value = "failed")]
    Failed,
}
#[derive(Debug, Clone, PartialEq, Eq, EnumIter, DeriveActiveEnum, Copy, Serialize, Deserialize)]
#[sea_orm(
    rs_type = "Enum",
    db_type = "Enum",
    enum_name = "descriptive_progress_type"
)]
pub enum DescriptiveProgressType {
    #[sea_orm(string_value = "initiated")]
    Initiated,
    #[sea_orm(string_value = "in_progress")]
    InProgress,
    #[sea_orm(string_value = "consolidated")]
    Consolidated,
}
#[derive(Debug, Clone, PartialEq, Eq, EnumIter, DeriveActiveEnum, Copy, Serialize, Deserialize)]
#[sea_orm(rs_type = "Enum", db_type = "Enum", enum_name = "document_type")]
pub enum DocumentType {
    #[sea_orm(string_value = "V")]
    V,
    #[sea_orm(string_value = "E")]
    E,
    #[sea_orm(string_value = "P")]
    P,
}
#[derive(Debug, Clone, PartialEq, Eq, EnumIter, DeriveActiveEnum, Copy, Serialize, Deserialize)]
#[sea_orm(rs_type = "Enum", db_type = "Enum", enum_name = "employee_type")]
pub enum EmployeeType {
    #[sea_orm(string_value = "director")]
    Director,
    #[sea_orm(string_value = "coordinator")]
    Coordinator,
    #[sea_orm(string_value = "teacher")]
    Teacher,
    #[sea_orm(string_value = "administrative")]
    Administrative,
}
#[derive(Debug, Clone, PartialEq, Eq, EnumIter, DeriveActiveEnum, Copy, Serialize, Deserialize)]
#[sea_orm(rs_type = "Enum", db_type = "Enum", enum_name = "enrollment_status")]
pub enum EnrollmentStatus {
    #[sea_orm(string_value = "active")]
    Active,
    #[sea_orm(string_value = "withdrawn")]
    Withdrawn,
    #[sea_orm(string_value = "transferred")]
    Transferred,
    #[sea_orm(string_value = "promoted")]
    Promoted,
    #[sea_orm(string_value = "repeating")]
    Repeating,
    #[sea_orm(string_value = "graduated")]
    Graduated,
    #[sea_orm(string_value = "cancelled")]
    Cancelled,
}
#[derive(Debug, Clone, PartialEq, Eq, EnumIter, DeriveActiveEnum, Copy, Serialize, Deserialize)]
#[sea_orm(rs_type = "Enum", db_type = "Enum", enum_name = "evaluation_status")]
pub enum EvaluationStatus {
    #[sea_orm(string_value = "draft")]
    Draft,
    #[sea_orm(string_value = "published")]
    Published,
    #[sea_orm(string_value = "closed")]
    Closed,
    #[sea_orm(string_value = "cancelled")]
    Cancelled,
}
#[derive(Debug, Clone, PartialEq, Eq, EnumIter, DeriveActiveEnum, Copy, Serialize, Deserialize)]
#[sea_orm(rs_type = "Enum", db_type = "Enum", enum_name = "gender_type")]
pub enum GenderType {
    #[sea_orm(string_value = "male")]
    Male,
    #[sea_orm(string_value = "female")]
    Female,
    #[sea_orm(string_value = "other")]
    Other,
    #[sea_orm(string_value = "unspecified")]
    Unspecified,
}
#[derive(Debug, Clone, PartialEq, Eq, EnumIter, DeriveActiveEnum, Copy, Serialize, Deserialize)]
#[sea_orm(rs_type = "Enum", db_type = "Enum", enum_name = "grading_regime_type")]
pub enum GradingRegimeType {
    #[sea_orm(string_value = "descriptive")]
    Descriptive,
    #[sea_orm(string_value = "qualitative_primary")]
    QualitativePrimary,
    #[sea_orm(string_value = "quantitative_1_20")]
    Quantitative120,
}
#[derive(Debug, Clone, PartialEq, Eq, EnumIter, DeriveActiveEnum, Copy, Serialize, Deserialize)]
#[sea_orm(
    rs_type = "Enum",
    db_type = "Enum",
    enum_name = "guardian_relationship_type"
)]
pub enum GuardianRelationshipType {
    #[sea_orm(string_value = "mother")]
    Mother,
    #[sea_orm(string_value = "father")]
    Father,
    #[sea_orm(string_value = "grandparent")]
    Grandparent,
    #[sea_orm(string_value = "sibling")]
    Sibling,
    #[sea_orm(string_value = "tutor")]
    Tutor,
    #[sea_orm(string_value = "other")]
    Other,
}
#[derive(Debug, Clone, PartialEq, Eq, EnumIter, DeriveActiveEnum, Copy, Serialize, Deserialize)]
#[sea_orm(rs_type = "Enum", db_type = "Enum", enum_name = "qualitative_ebra")]
pub enum QualitativeEbra {
    #[sea_orm(string_value = "E")]
    E,
    #[sea_orm(string_value = "B")]
    B,
    #[sea_orm(string_value = "R")]
    R,
    #[sea_orm(string_value = "A")]
    A,
}
#[derive(Debug, Clone, PartialEq, Eq, EnumIter, DeriveActiveEnum, Copy, Serialize, Deserialize)]
#[sea_orm(
    rs_type = "Enum",
    db_type = "Enum",
    enum_name = "qualitative_final_letter"
)]
pub enum QualitativeFinalLetter {
    #[sea_orm(string_value = "A")]
    A,
    #[sea_orm(string_value = "B")]
    B,
    #[sea_orm(string_value = "C")]
    C,
    #[sea_orm(string_value = "D")]
    D,
    #[sea_orm(string_value = "E")]
    E,
}
#[derive(Debug, Clone, PartialEq, Eq, EnumIter, DeriveActiveEnum, Copy, Serialize, Deserialize)]
#[sea_orm(rs_type = "Enum", db_type = "Enum", enum_name = "school_year_status")]
pub enum SchoolYearStatus {
    #[sea_orm(string_value = "planned")]
    Planned,
    #[sea_orm(string_value = "active")]
    Active,
    #[sea_orm(string_value = "closed")]
    Closed,
}
#[derive(Debug, Clone, PartialEq, Eq, EnumIter, DeriveActiveEnum, Copy, Serialize, Deserialize)]
#[sea_orm(
    rs_type = "Enum",
    db_type = "Enum",
    enum_name = "teacher_assignment_role"
)]
pub enum TeacherAssignmentRole {
    #[sea_orm(string_value = "primary")]
    Primary,
    #[sea_orm(string_value = "co_teacher")]
    CoTeacher,
    #[sea_orm(string_value = "assistant")]
    Assistant,
    #[sea_orm(string_value = "substitute")]
    Substitute,
}
#[derive(Debug, Clone, PartialEq, Eq, EnumIter, DeriveActiveEnum, Copy, Serialize, Deserialize)]
#[sea_orm(
    rs_type = "Enum",
    db_type = "Enum",
    enum_name = "teacher_assignment_status"
)]
pub enum TeacherAssignmentStatus {
    #[sea_orm(string_value = "active")]
    Active,
    #[sea_orm(string_value = "inactive")]
    Inactive,
}
#[derive(Debug, Clone, PartialEq, Eq, EnumIter, DeriveActiveEnum, Copy, Serialize, Deserialize)]
#[sea_orm(rs_type = "Enum", db_type = "Enum", enum_name = "user_status")]
pub enum UserStatus {
    #[sea_orm(string_value = "active")]
    Active,
    #[sea_orm(string_value = "inactive")]
    Inactive,
    #[sea_orm(string_value = "blocked")]
    Blocked,
}
