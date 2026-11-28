//! Contratos del calendario académico: DTOs de entrada y salida.
//!
//! Los enums de SeaORM se serializan como variantes Rust (`Planned`, `Primary`,
//! …), pero el contrato HTTP del frontend usa los valores estables de la base
//! (`planned`, `primary`, …). Los helpers `*_to_str`/`parse_status` fijan esa
//! traducción en un solo lugar.

use chrono::NaiveDate;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::models::_entities::{
    academic_levels, academic_terms, school_years,
    sea_orm_active_enums::{AcademicStage, GradingRegimeType, SchoolYearStatus},
};

// =============================================================================
// Helpers enum <-> string
// =============================================================================

#[must_use]
pub fn status_to_str(status: SchoolYearStatus) -> &'static str {
    match status {
        SchoolYearStatus::Planned => "planned",
        SchoolYearStatus::Active => "active",
        SchoolYearStatus::Closed => "closed",
    }
}

/// Traduce el `status` recibido por la API al enum de base de datos.
///
/// # Errors
///
/// Cuando el valor no es uno de los estados oficiales.
pub fn parse_status(raw: &str) -> Result<SchoolYearStatus, String> {
    match raw {
        "planned" => Ok(SchoolYearStatus::Planned),
        "active" => Ok(SchoolYearStatus::Active),
        "closed" => Ok(SchoolYearStatus::Closed),
        other => Err(format!(
            "invalid status '{other}' (expected planned, active or closed)"
        )),
    }
}

#[must_use]
pub fn stage_to_str(stage: AcademicStage) -> &'static str {
    match stage {
        AcademicStage::Preschool => "preschool",
        AcademicStage::Primary => "primary",
        AcademicStage::HighSchool => "high_school",
    }
}

#[must_use]
pub fn regime_to_str(regime: GradingRegimeType) -> &'static str {
    match regime {
        GradingRegimeType::Descriptive => "descriptive",
        GradingRegimeType::QualitativePrimary => "qualitative_primary",
        GradingRegimeType::Quantitative120 => "quantitative_1_20",
    }
}

// =============================================================================
// DTOs de entrada
// =============================================================================

/// Query string de `GET /api/v1/school-years`: filtro opcional por estado +
/// paginación Loco (`page`/`page_size`).
#[derive(Debug, Deserialize)]
pub struct ListSchoolYearsQuery {
    pub status: Option<String>,
    #[serde(flatten)]
    pub pagination: loco_rs::model::query::PaginationQuery,
}

/// Payload de `POST /api/v1/school-years`.
///
/// `code` (`2026-2027`) y `name` (`Año Escolar 2026-2027`) se derivan de
/// `year_start`; las fechas son opcionales y por defecto van del 1 de
/// septiembre al 31 de julio del año siguiente.
#[derive(Debug, Deserialize)]
pub struct CreateSchoolYearRequest {
    pub year_start: i32,
    pub start_date: Option<NaiveDate>,
    pub end_date: Option<NaiveDate>,
}

impl CreateSchoolYearRequest {
    /// Valida la forma del payload (rango del año y orden de fechas).
    ///
    /// # Errors
    ///
    /// Mensaje listo para `400 validation_error`.
    pub fn validate(&self) -> Result<(), String> {
        if !(2010..=2100).contains(&self.year_start) {
            return Err("year_start must be between 2010 and 2100".to_string());
        }
        validate_date_range(self.start_date, self.end_date)
    }
}

/// Payload de `PATCH /api/v1/school-years/{id}`.
///
/// Las fechas solo pueden cambiar mientras el año está `planned`. El `status`
/// solo admite transiciones unidireccionales (`planned → active → closed`).
#[derive(Debug, Deserialize)]
pub struct UpdateSchoolYearRequest {
    pub start_date: Option<NaiveDate>,
    pub end_date: Option<NaiveDate>,
    pub status: Option<String>,
}

impl UpdateSchoolYearRequest {
    /// Valida el orden de las fechas cuando se envían ambas.
    ///
    /// # Errors
    ///
    /// Mensaje listo para `400 validation_error`.
    pub fn validate(&self) -> Result<(), String> {
        validate_date_range(self.start_date, self.end_date)
    }
}

/// Payload de `PATCH /api/v1/school-years/{year_id}/terms/{term_id}`.
///
/// Los lapsos se crean junto con el año: solo se editan fechas y apertura.
#[derive(Debug, Deserialize)]
pub struct UpdateTermRequest {
    pub start_date: Option<NaiveDate>,
    pub end_date: Option<NaiveDate>,
    pub is_open: Option<bool>,
    pub force_open: Option<bool>,
}

impl UpdateTermRequest {
    /// Valida el orden de las fechas cuando se envían ambas.
    ///
    /// # Errors
    ///
    /// Mensaje listo para `400 validation_error`.
    pub fn validate(&self) -> Result<(), String> {
        validate_date_range(self.start_date, self.end_date)
    }
}

/// Payload de `PATCH /api/v1/academic-levels/{id}`.
///
/// Solo permite habilitar o deshabilitar un nivel; los niveles se siembran con
/// la migración y no se crean ni se borran.
#[derive(Debug, Deserialize)]
pub struct UpdateLevelRequest {
    pub is_active: bool,
}

fn validate_date_range(start: Option<NaiveDate>, end: Option<NaiveDate>) -> Result<(), String> {
    if let (Some(start), Some(end)) = (start, end)
        && end <= start
    {
        return Err("end_date must be greater than start_date".to_string());
    }
    Ok(())
}

// =============================================================================
// DTOs de salida
// =============================================================================

#[derive(Debug, Serialize)]
pub struct SchoolYearResponse {
    pub id: Uuid,
    pub code: String,
    pub name: String,
    pub start_date: NaiveDate,
    pub end_date: NaiveDate,
    pub status: String,
    /// Lapsos del año (0 si no tiene ninguno).
    pub term_count: u8,
    /// Lapsos abiertos del año.
    pub open_terms: u8,
}

impl SchoolYearResponse {
    /// Compone la respuesta con los conteos de lapsos calculados en servidor.
    #[must_use]
    pub fn with_term_counts(model: &school_years::Model, term_count: u8, open_terms: u8) -> Self {
        Self {
            id: model.id,
            code: model.code.clone(),
            name: model.name.clone(),
            start_date: model.start_date,
            end_date: model.end_date,
            status: status_to_str(model.status).to_string(),
            term_count,
            open_terms,
        }
    }
}

impl From<&school_years::Model> for SchoolYearResponse {
    fn from(model: &school_years::Model) -> Self {
        Self::with_term_counts(model, 0, 0)
    }
}

impl From<school_years::Model> for SchoolYearResponse {
    fn from(model: school_years::Model) -> Self {
        Self::from(&model)
    }
}

#[derive(Debug, Serialize)]
pub struct AcademicTermResponse {
    pub id: Uuid,
    pub school_year_id: Uuid,
    pub term_number: i16,
    pub name: Option<String>,
    pub start_date: NaiveDate,
    pub end_date: NaiveDate,
    pub is_open: bool,
    pub force_open: bool,
}

impl From<&academic_terms::Model> for AcademicTermResponse {
    fn from(model: &academic_terms::Model) -> Self {
        Self {
            id: model.id,
            school_year_id: model.school_year_id,
            term_number: model.term_number,
            name: model.name.clone(),
            start_date: model.start_date,
            end_date: model.end_date,
            is_open: model.is_open,
            force_open: model.force_open,
        }
    }
}

/// Impacto estimado de cerrar un lapso (Bloque 5): qué se consolidaría y cuántas
/// filas faltarían. Solo lectura; no dispara el cierre.
#[derive(Debug, Serialize)]
pub struct CloseImpactResponse {
    pub draft_evaluations: u64,
    pub primary_subjects_to_consolidate: u64,
    pub enrollments_without_result: u64,
}

/// Estudiante de Primaria sin literal integral completo al cerrar el año
/// (ADR-0025). La lista del checklist se acota a 10 entradas.
#[derive(Debug, Serialize)]
pub struct YearCloseUnresolvedEnrollment {
    pub enrollment_id: Uuid,
    pub student_name: String,
    pub reason: String,
}

/// Resumen proyectado de resoluciones de matrícula.
#[derive(Debug, Serialize)]
pub struct YearCloseProjected {
    pub promoted: u64,
    pub repeating: u64,
    pub graduated: u64,
    pub unresolved: u64,
}

/// Impacto real de cerrar un año escolar. Solo lectura; no dispara el cierre.
#[derive(Debug, Serialize)]
pub struct YearCloseImpactResponse {
    pub open_terms: u64,
    pub draft_evaluations: u64,
    pub primary_without_integral: u64,
    pub total_unresolved: u64,
    pub unresolved_enrollments: Vec<YearCloseUnresolvedEnrollment>,
    pub projected: YearCloseProjected,
}

// =============================================================================
// Clonación de estructura (ADR-0026)
// =============================================================================

fn default_copy_capacity() -> bool {
    true
}

/// Opciones compartidas por la vista previa y la clonación.
#[derive(Debug, Clone, Deserialize)]
pub struct CloneStructureOptions {
    /// Año origen; puede estar `closed` porque solo se lee.
    pub source_school_year_id: Uuid,
    #[serde(default)]
    pub copy_homeroom_team: bool,
    #[serde(default)]
    pub copy_specialists: bool,
    /// Por defecto se conserva la capacidad del curso origen.
    #[serde(default = "default_copy_capacity")]
    pub copy_capacity: bool,
}

impl CloneStructureOptions {
    /// Valida la forma del payload.
    ///
    /// # Errors
    ///
    /// Cuando el origen y el destino son el mismo año.
    pub fn validate(&self, target_id: Uuid) -> Result<(), String> {
        if self.source_school_year_id == target_id {
            return Err(
                "source_school_year_id must differ from the target school year".to_string(),
            );
        }
        Ok(())
    }
}

/// Payload de `POST /api/v1/school-years/{id}/clone-structure`.
pub type CloneStructureRequest = CloneStructureOptions;

/// Query string de `GET /api/v1/school-years/{id}/clone-structure/preview`.
pub type CloneStructurePreviewQuery = CloneStructureOptions;

#[derive(Debug, Clone, Serialize)]
pub struct ClonePlannedCourse {
    pub source_course_id: Uuid,
    pub level_id: Uuid,
    pub level_name: String,
    pub section: String,
    pub subjects: usize,
}

#[derive(Debug, Clone, Serialize)]
pub struct CloneSkippedCourse {
    pub source_course_id: Uuid,
    pub level_id: Uuid,
    pub level_name: String,
    pub section: String,
    pub reason: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct CloneSkippedLevel {
    pub level_id: Uuid,
    pub level_name: String,
    pub courses: usize,
}

#[derive(Debug, Clone, Serialize)]
pub struct CloneSkippedTeacher {
    pub source_course_id: Uuid,
    pub employee_id: Uuid,
    pub role: String,
    pub name: String,
    pub reason: String,
}

/// Proyección de la clonación. No escribe; la misma función alimenta el `POST`.
#[derive(Debug, Serialize)]
pub struct CloneStructurePreviewResponse {
    pub source_school_year_id: Uuid,
    pub source_school_year_name: String,
    pub target_school_year_id: Uuid,
    pub target_school_year_name: String,
    pub planned_courses: Vec<ClonePlannedCourse>,
    pub planned_team_members: usize,
    pub planned_specialists: usize,
    pub skipped_existing_courses: Vec<CloneSkippedCourse>,
    pub skipped_inactive_levels: Vec<CloneSkippedLevel>,
    pub skipped_inactive_teachers: Vec<CloneSkippedTeacher>,
    pub skipped_conflicting_teachers: Vec<CloneSkippedTeacher>,
    pub skipped_existing_specialists: usize,
}

/// Resultado de una clonación ya aplicada en una sola transacción.
#[derive(Debug, Serialize)]
pub struct CloneStructureResponse {
    pub created_courses: usize,
    pub created_course_subjects: usize,
    pub created_team_members: usize,
    pub created_specialists: usize,
    pub renamed_existing_courses: usize,
    pub created_course_ids: Vec<Uuid>,
    pub skipped_existing_courses: Vec<CloneSkippedCourse>,
    pub skipped_inactive_levels: Vec<CloneSkippedLevel>,
    pub skipped_inactive_teachers: Vec<CloneSkippedTeacher>,
    pub skipped_conflicting_teachers: Vec<CloneSkippedTeacher>,
    pub skipped_existing_specialists: usize,
}

// =============================================================================
// Promoción de año completo (ADR-0027)
// =============================================================================

/// Re-mapeado decidido por el usuario en la tabla de la vista previa.
#[derive(Debug, Clone, Deserialize)]
pub struct PromoteYearOverride {
    pub enrollment_id: Uuid,
    pub target_course_id: Uuid,
}

/// Opciones compartidas por la vista previa y la promoción de año completo.
#[derive(Debug, Clone, Deserialize)]
pub struct PromoteYearOptions {
    /// Año cerrado del que se toman las matrículas `promoted`/`repeating`.
    pub source_school_year_id: Uuid,
    /// Permite ampliar el cupo de los cursos destino dentro de la transacción.
    #[serde(default)]
    pub auto_expand_capacity: bool,
    /// Asignaciones revisadas en la tabla; las no válidas se ignoran.
    #[serde(default)]
    pub mapping_overrides: Vec<PromoteYearOverride>,
}

impl PromoteYearOptions {
    /// Valida la forma del payload.
    ///
    /// # Errors
    ///
    /// Cuando el origen y el destino son el mismo año.
    pub fn validate(&self, target_id: Uuid) -> Result<(), String> {
        if self.source_school_year_id == target_id {
            return Err(
                "source_school_year_id must differ from the target school year".to_string(),
            );
        }
        Ok(())
    }
}

/// Alias del body de `POST /api/v1/school-years/{id}/promote-year`.
pub type PromoteYearRequest = PromoteYearOptions;

/// Alias de la query de `GET /api/v1/school-years/{id}/promote-year/preview`.
pub type PromoteYearPreviewQuery = PromoteYearOptions;

/// Asignación propuesta para una matrícula del año cerrado.
#[derive(Debug, Serialize)]
pub struct PromoteYearProposal {
    pub enrollment_id: Uuid,
    pub student_id: Uuid,
    pub student_name: String,
    pub source_course_id: Uuid,
    pub source_status: String,
    pub target_course_id: Uuid,
    /// `same_section`, `unique_section`, `balanced` u `override`.
    pub mapping: String,
}

/// Matrícula omitida del lote, con motivo legible.
#[derive(Debug, Serialize)]
pub struct PromoteYearOmission {
    pub enrollment_id: Uuid,
    pub student_name: String,
    pub status: String,
    pub reason: String,
}

/// Cupo de un curso destino que recibe estudiantes del lote.
#[derive(Debug, Serialize)]
pub struct PromoteYearCourseSummary {
    pub course_id: Uuid,
    pub planned_incoming: u64,
    pub current_active: u64,
    pub max_capacity: i32,
    pub free_slots: u64,
    pub capacity_deficit: u64,
    pub proposed_capacity: i32,
    pub can_auto_expand: bool,
}

/// Proyección de solo lectura; la misma función alimenta el `POST`.
#[derive(Debug, Serialize)]
pub struct PromoteYearPreviewResponse {
    pub source_school_year_id: Uuid,
    pub source_school_year_name: String,
    pub target_school_year_id: Uuid,
    pub target_school_year_name: String,
    pub planned: Vec<PromoteYearProposal>,
    pub skipped: Vec<PromoteYearOmission>,
    pub courses: Vec<PromoteYearCourseSummary>,
    pub planned_count: usize,
    pub skipped_unresolved: usize,
    pub capacity_conflicts: usize,
}

/// Resultado de la promoción aplicada en una sola transacción.
#[derive(Debug, Serialize)]
pub struct PromoteYearResponse {
    pub created: u64,
    pub skipped_ineligible: u64,
    pub skipped_already_enrolled: u64,
    pub skipped_unresolved: u64,
    pub expanded_courses: Vec<Uuid>,
    pub created_enrollment_ids: Vec<Uuid>,
    pub courses: Vec<PromoteYearCourseSummary>,
}

#[derive(Debug, Serialize)]
pub struct AcademicLevelResponse {
    pub id: Uuid,
    pub level_number: i16,
    pub name: String,
    pub stage: String,
    pub grading_regime: String,
    pub stage_order: i16,
    pub is_active: bool,
}

impl From<&academic_levels::Model> for AcademicLevelResponse {
    fn from(model: &academic_levels::Model) -> Self {
        Self {
            id: model.id,
            level_number: model.level_number,
            name: model.name.clone(),
            stage: stage_to_str(model.stage).to_string(),
            grading_regime: regime_to_str(model.grading_regime).to_string(),
            stage_order: model.stage_order,
            is_active: model.is_active,
        }
    }
}

impl From<academic_levels::Model> for AcademicLevelResponse {
    fn from(model: academic_levels::Model) -> Self {
        Self::from(&model)
    }
}
