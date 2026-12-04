use crate::models::_entities::sea_orm_active_enums::{
    AcademicStage, DocumentType, EmployeeType, GradingRegimeType, SchoolYearStatus, UserStatus,
};

#[must_use]
pub fn document_type_to_str(document_type: DocumentType) -> &'static str {
    match document_type {
        DocumentType::V => "V",
        DocumentType::E => "E",
        DocumentType::P => "P",
    }
}

pub fn parse_document_type(raw: &str) -> Result<DocumentType, String> {
    match raw.trim().to_uppercase().as_str() {
        "V" => Ok(DocumentType::V),
        "E" => Ok(DocumentType::E),
        "P" => Ok(DocumentType::P),
        other => Err(format!(
            "invalid document_type '{other}' (expected V, E or P)"
        )),
    }
}

#[must_use]
pub fn employee_type_to_str(employee_type: EmployeeType) -> &'static str {
    match employee_type {
        EmployeeType::Director => "director",
        EmployeeType::Coordinator => "coordinator",
        EmployeeType::Teacher => "teacher",
        EmployeeType::Administrative => "administrative",
    }
}

#[must_use]
pub fn user_status_to_str(status: UserStatus) -> &'static str {
    match status {
        UserStatus::Active => "active",
        UserStatus::Inactive => "inactive",
        UserStatus::Blocked => "blocked",
    }
}

#[must_use]
pub fn school_year_status_to_str(status: SchoolYearStatus) -> &'static str {
    match status {
        SchoolYearStatus::Planned => "planned",
        SchoolYearStatus::Active => "active",
        SchoolYearStatus::Closed => "closed",
    }
}

#[must_use]
pub fn academic_stage_to_str(stage: AcademicStage) -> &'static str {
    match stage {
        AcademicStage::Preschool => "preschool",
        AcademicStage::Primary => "primary",
        AcademicStage::HighSchool => "high_school",
    }
}

#[must_use]
pub fn grading_regime_to_str(regime: GradingRegimeType) -> &'static str {
    match regime {
        GradingRegimeType::Descriptive => "descriptive",
        GradingRegimeType::QualitativePrimary => "qualitative_primary",
        GradingRegimeType::Quantitative120 => "quantitative_1_20",
    }
}
