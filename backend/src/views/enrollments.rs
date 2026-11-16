//! Contratos de matrículas: DTOs de entrada y salida.
//!
//! Los enums de SeaORM se traducen a los valores estables de la base
//! (`active`, `primary`, `withdrawn`, …) con helpers `*_to_str`/`parse_*`. La
//! escala de calificación **no** se recibe ni se persiste: es derivada de la
//! etapa del nivel del curso (`academic_level.grading_regime`).

use chrono::NaiveDate;
use loco_rs::model::query::PaginationQuery;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::models::_entities::{
    academic_levels, course_subjects, courses, employees, enrollments, people, school_years,
    sea_orm_active_enums::{EnrollmentStatus, TeacherAssignmentRole, TeacherAssignmentStatus},
    students, subjects, teacher_assignments,
};
use crate::services::enrollments::subject_scope::{SubjectScope, YearSpan};

use crate::views::academic_calendar::{regime_to_str, stage_to_str};

// =============================================================================
// Helpers enum <-> string
// =============================================================================

#[must_use]
pub fn enrollment_status_to_str(status: EnrollmentStatus) -> &'static str {
    match status {
        EnrollmentStatus::Active => "active",
        EnrollmentStatus::Withdrawn => "withdrawn",
        EnrollmentStatus::Transferred => "transferred",
        EnrollmentStatus::Promoted => "promoted",
        EnrollmentStatus::Repeating => "repeating",
        EnrollmentStatus::Graduated => "graduated",
        EnrollmentStatus::Cancelled => "cancelled",
    }
}

/// Traduce el `status` de matrícula recibido por la API al enum de base.
///
/// # Errors
///
/// Cuando el valor no es un estado oficial.
pub fn parse_enrollment_status(raw: &str) -> Result<EnrollmentStatus, String> {
    match raw.trim().to_lowercase().as_str() {
        "active" => Ok(EnrollmentStatus::Active),
        "withdrawn" => Ok(EnrollmentStatus::Withdrawn),
        "transferred" => Ok(EnrollmentStatus::Transferred),
        "promoted" => Ok(EnrollmentStatus::Promoted),
        "repeating" => Ok(EnrollmentStatus::Repeating),
        "graduated" => Ok(EnrollmentStatus::Graduated),
        "cancelled" => Ok(EnrollmentStatus::Cancelled),
        other => Err(format!("invalid status '{other}'")),
    }
}

#[must_use]
pub fn teacher_role_to_str(role: TeacherAssignmentRole) -> &'static str {
    match role {
        TeacherAssignmentRole::Primary => "primary",
        TeacherAssignmentRole::CoTeacher => "co_teacher",
        TeacherAssignmentRole::Assistant => "assistant",
        TeacherAssignmentRole::Substitute => "substitute",
    }
}

/// Traduce el `role` de asignación recibido por la API al enum de base.
///
/// # Errors
///
/// Cuando el valor no es un rol docente oficial.
pub fn parse_teacher_role(raw: &str) -> Result<TeacherAssignmentRole, String> {
    match raw.trim().to_lowercase().as_str() {
        "primary" => Ok(TeacherAssignmentRole::Primary),
        "co_teacher" => Ok(TeacherAssignmentRole::CoTeacher),
        "assistant" => Ok(TeacherAssignmentRole::Assistant),
        "substitute" => Ok(TeacherAssignmentRole::Substitute),
        other => Err(format!("invalid role '{other}'")),
    }
}

#[must_use]
pub fn teacher_status_to_str(status: TeacherAssignmentStatus) -> &'static str {
    match status {
        TeacherAssignmentStatus::Active => "active",
        TeacherAssignmentStatus::Inactive => "inactive",
    }
}

/// Traduce el `status` de asignación recibido por la API al enum de base.
///
/// # Errors
///
/// Cuando el valor no es un estado oficial.
pub fn parse_teacher_status(raw: &str) -> Result<TeacherAssignmentStatus, String> {
    match raw.trim().to_lowercase().as_str() {
        "active" => Ok(TeacherAssignmentStatus::Active),
        "inactive" => Ok(TeacherAssignmentStatus::Inactive),
        other => Err(format!("invalid status '{other}'")),
    }
}

// =============================================================================
// Validación de forma compartida
// =============================================================================

fn validate_report_order(order: Option<i32>) -> Result<(), String> {
    if let Some(order) = order
        && order <= 0
    {
        return Err("report_card_order must be greater than zero".to_string());
    }
    Ok(())
}

fn validate_code(code: Option<&str>) -> Result<(), String> {
    if let Some(code) = code
        && code.trim().chars().count() > 30
    {
        return Err("code must be at most 30 characters".to_string());
    }
    Ok(())
}

fn validate_name(name: &str) -> Result<(), String> {
    let trimmed = name.trim();
    if trimmed.is_empty() || trimmed.chars().count() > 100 {
        return Err("name must be between 1 and 100 characters".to_string());
    }
    Ok(())
}

fn validate_workload(workload: Option<f64>) -> Result<(), String> {
    if let Some(workload) = workload
        && (!workload.is_finite() || !(0.0..=100.0).contains(&workload))
    {
        return Err("workload_percentage must be between 0 and 100".to_string());
    }
    Ok(())
}

fn validate_assignment_dates(
    valid_from: Option<NaiveDate>,
    valid_until: Option<NaiveDate>,
) -> Result<(), String> {
    if let (Some(valid_from), Some(valid_until)) = (valid_from, valid_until)
        && valid_until < valid_from
    {
        return Err("valid_until must be greater than or equal to valid_from".to_string());
    }
    Ok(())
}

/// Convierte el porcentaje recibido a `NUMERIC(5,2)` con dos decimales.
///
/// # Errors
///
/// Cuando el valor no es finito o está fuera de `0..=100`.
pub fn workload_to_decimal(workload: f64) -> Result<sea_orm::prelude::Decimal, String> {
    validate_workload(Some(workload))?;
    let cents = (workload * 100.0).round();
    Ok(sea_orm::prelude::Decimal::new(cents as i64, 2))
}

// =============================================================================
// Subjects
// =============================================================================

/// Payload de `POST /api/v1/subjects`.
///
/// La UI no envía `code`: el backend lo compone con las iniciales del nombre y
/// las etapas elegidas (`preschool`/`primary`, con `primary` por defecto). El
/// `code` sigue aceptándose para compatibilidad con clientes antiguos, la seed
/// y los tests.
#[derive(Debug, Deserialize)]
pub struct CreateSubjectRequest {
    pub code: Option<String>,
    pub name: String,
    #[serde(default)]
    pub is_specialty: bool,
    pub report_card_order: Option<i32>,
    /// Etapa Preescolar del alcance cuando no se envía `code`.
    pub preschool: Option<bool>,
    /// Etapa Primaria del alcance cuando no se envía `code` (default `true`).
    pub primary: Option<bool>,
}

impl CreateSubjectRequest {
    /// Valida la forma del payload de materia, incluido el alcance del código.
    ///
    /// # Errors
    ///
    /// Mensaje listo para `400 validation_error`.
    pub fn validate(&self) -> Result<(), String> {
        validate_code(self.code.as_deref())?;
        let has_code = self
            .code
            .as_deref()
            .is_some_and(|code| !code.trim().is_empty());
        if has_code {
            SubjectScope::parse(self.code.as_deref())?;
        } else if !self.primary.unwrap_or(true) && !self.preschool.unwrap_or(false) {
            return Err("select at least one stage (preschool or primary)".to_string());
        }
        validate_name(&self.name)?;
        validate_report_order(self.report_card_order)
    }
}

/// Payload de `PATCH /api/v1/subjects/{id}`. Todos los campos son opcionales;
/// el servicio exige al menos uno. `code: ""` limpia el código. Las etapas
/// recomponen el código desde el mnemónico actual.
#[derive(Debug, Default, Deserialize)]
pub struct UpdateSubjectRequest {
    pub code: Option<String>,
    pub name: Option<String>,
    pub is_specialty: Option<bool>,
    pub report_card_order: Option<i32>,
    pub preschool: Option<bool>,
    pub primary: Option<bool>,
}

impl UpdateSubjectRequest {
    /// Valida que haya al menos un campo y la forma de los presentes.
    ///
    /// # Errors
    ///
    /// Mensaje listo para `400 validation_error`.
    pub fn validate(&self) -> Result<(), String> {
        if self.code.is_none()
            && self.name.is_none()
            && self.is_specialty.is_none()
            && self.report_card_order.is_none()
            && self.preschool.is_none()
            && self.primary.is_none()
        {
            return Err("at least one field must be provided".to_string());
        }
        validate_code(self.code.as_deref())?;
        SubjectScope::parse(self.code.as_deref())?;
        if let Some(name) = self.name.as_deref() {
            validate_name(name)?;
        }
        validate_report_order(self.report_card_order)
    }
}

#[derive(Debug, Serialize)]
pub struct SubjectResponse {
    pub id: Uuid,
    pub code: Option<String>,
    pub name: String,
    pub is_specialty: bool,
    pub report_card_order: Option<i32>,
    /// Alcance derivado de `code`: etapa(s) y rango de años de Bachillerato.
    pub scope: SubjectScopeResponse,
}

/// Rango de años de Bachillerato en el que aplica una materia.
#[derive(Debug, Serialize)]
pub struct HighSchoolYears {
    pub from: i16,
    pub to: i16,
}

/// Alcance de una materia tal como lo consume la UI.
#[derive(Debug, Serialize)]
pub struct SubjectScopeResponse {
    /// `global` (visible en cualquier curso) o `scoped`.
    pub kind: String,
    pub preschool: bool,
    pub primary: bool,
    pub high_school_years: Option<HighSchoolYears>,
    /// Etiqueta corta en español (`Primaria · Bachillerato 1.º–5.º`).
    pub label: String,
}

impl From<&SubjectScope> for SubjectScopeResponse {
    fn from(scope: &SubjectScope) -> Self {
        match scope {
            SubjectScope::Global => Self {
                kind: "global".to_string(),
                preschool: false,
                primary: false,
                high_school_years: None,
                label: scope.label(),
            },
            SubjectScope::Scoped {
                preschool,
                primary,
                high_school,
            } => Self {
                kind: "scoped".to_string(),
                preschool: *preschool,
                primary: *primary,
                high_school_years: high_school.map(HighSchoolYears::from),
                label: scope.label(),
            },
        }
    }
}

impl From<YearSpan> for HighSchoolYears {
    fn from(span: YearSpan) -> Self {
        Self {
            from: span.from,
            to: span.to,
        }
    }
}

impl From<&subjects::Model> for SubjectResponse {
    fn from(model: &subjects::Model) -> Self {
        let scope = SubjectScope::parse(model.code.as_deref()).unwrap_or_default();
        Self {
            id: model.id,
            code: model.code.clone(),
            name: model.name.clone(),
            is_specialty: model.is_specialty,
            report_card_order: model.report_card_order,
            scope: SubjectScopeResponse::from(&scope),
        }
    }
}

impl From<subjects::Model> for SubjectResponse {
    fn from(model: subjects::Model) -> Self {
        Self::from(&model)
    }
}

/// Query string de `GET /api/v1/subjects`.
///
/// `stage` y `level_number` filtran el catálogo por el alcance derivado del
/// `code`; `level_number` exige `stage` (solo Bachillerato tiene años).
#[derive(Debug, Deserialize)]
pub struct ListSubjectsQuery {
    pub is_specialty: Option<bool>,
    pub stage: Option<String>,
    pub level_number: Option<i16>,
    #[serde(flatten)]
    pub pagination: PaginationQuery,
}

// =============================================================================
// Courses
// =============================================================================

/// Payload de `POST /api/v1/courses`.
///
/// La letra de la sección **no** se recibe: el servicio la calcula dentro de la
/// transacción a partir de las secciones hermanas del mismo año y nivel
/// (`U` para la primera, luego `A`..`Z`).
#[derive(Debug, Deserialize)]
pub struct CreateCourseRequest {
    pub school_year_id: Uuid,
    pub academic_level_id: Uuid,
    pub homeroom_teacher_id: Option<Uuid>,
    /// Docente auxiliar / asistente del aula (sin acceso a notas).
    pub assistant_teacher_id: Option<Uuid>,
    /// Docente suplente / secundario del aula (sin acceso a notas).
    pub substitute_teacher_id: Option<Uuid>,
    #[serde(default = "default_capacity")]
    pub max_capacity: i32,
}

fn default_capacity() -> i32 {
    30
}

impl CreateCourseRequest {
    /// Valida la forma del payload de curso.
    ///
    /// # Errors
    ///
    /// Mensaje listo para `400 validation_error`.
    pub fn validate(&self) -> Result<(), String> {
        if self.max_capacity <= 0 {
            return Err("max_capacity must be greater than zero".to_string());
        }
        Ok(())
    }
}

/// Payload de `PATCH /api/v1/courses/{id}`.
///
/// Los tres docentes del equipo de aula son tri-estado: ausente conserva,
/// `null` desvincula y un UUID fija el docente. La sección no se edita a mano:
/// la gobierna la numeración automática del servicio.
#[derive(Debug, Default, Deserialize)]
pub struct UpdateCourseRequest {
    #[serde(default, deserialize_with = "deserialize_optional_uuid")]
    pub homeroom_teacher_id: Option<Option<Uuid>>,
    #[serde(default, deserialize_with = "deserialize_optional_uuid")]
    pub assistant_teacher_id: Option<Option<Uuid>>,
    #[serde(default, deserialize_with = "deserialize_optional_uuid")]
    pub substitute_teacher_id: Option<Option<Uuid>>,
    pub max_capacity: Option<i32>,
}

fn deserialize_optional_uuid<'de, D>(deserializer: D) -> Result<Option<Option<Uuid>>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    Option::<Uuid>::deserialize(deserializer).map(Some)
}

impl UpdateCourseRequest {
    /// Valida que haya al menos un campo y la forma de los presentes.
    ///
    /// # Errors
    ///
    /// Mensaje listo para `400 validation_error`.
    pub fn validate(&self) -> Result<(), String> {
        if self.homeroom_teacher_id.is_none()
            && self.assistant_teacher_id.is_none()
            && self.substitute_teacher_id.is_none()
            && self.max_capacity.is_none()
        {
            return Err("at least one field must be provided".to_string());
        }
        if let Some(max_capacity) = self.max_capacity
            && max_capacity <= 0
        {
            return Err("max_capacity must be greater than zero".to_string());
        }
        Ok(())
    }
}

#[derive(Debug, Serialize)]
pub struct AcademicLevelSummary {
    pub id: Uuid,
    pub level_number: i16,
    pub name: String,
    pub stage: String,
    pub grading_regime: String,
}

impl From<&academic_levels::Model> for AcademicLevelSummary {
    fn from(model: &academic_levels::Model) -> Self {
        Self {
            id: model.id,
            level_number: model.level_number,
            name: model.name.clone(),
            stage: stage_to_str(model.stage).to_string(),
            grading_regime: regime_to_str(model.grading_regime).to_string(),
        }
    }
}

#[derive(Debug, Serialize)]
pub struct SchoolYearSummary {
    pub id: Uuid,
    pub code: String,
    pub name: String,
}

impl From<&school_years::Model> for SchoolYearSummary {
    fn from(model: &school_years::Model) -> Self {
        Self {
            id: model.id,
            code: model.code.clone(),
            name: model.name.clone(),
        }
    }
}

#[derive(Debug, Serialize)]
pub struct CourseResponse {
    pub id: Uuid,
    pub school_year_id: Uuid,
    pub academic_level_id: Uuid,
    pub section: String,
    pub homeroom_teacher_id: Option<Uuid>,
    pub assistant_teacher_id: Option<Uuid>,
    pub substitute_teacher_id: Option<Uuid>,
    pub max_capacity: i32,
    /// Régimen de calificación derivado de la etapa del nivel; nunca se elige
    /// en el formulario.
    pub grading_regime: String,
    pub school_year: Option<SchoolYearSummary>,
    pub academic_level: AcademicLevelSummary,
    /// Docente de Aula / Profesor Guía con su nombre legible: la UI nunca
    /// muestra el UUID crudo.
    pub homeroom_teacher: Option<EmployeeSummary>,
    /// Docente auxiliar / asistente del aula (sin acceso a notas).
    pub assistant_teacher: Option<EmployeeSummary>,
    /// Docente suplente / secundario del aula (sin acceso a notas).
    pub substitute_teacher: Option<EmployeeSummary>,
    /// Curso del que se heredó el pensum al abrir esta sección, si hubo.
    pub copied_from_course_id: Option<Uuid>,
    /// Cantidad de materias copiadas desde `copied_from_course_id`.
    pub copied_course_subjects: usize,
    /// Cantidad de materias del catálogo enlazadas automáticamente al crear el
    /// curso (cuando no había pensum que heredar).
    pub populated_course_subjects: usize,
}

/// Equipo de aula de un curso, enriquecido con nombres legibles.
#[derive(Debug, Default, Serialize)]
pub struct CourseTeam {
    pub homeroom: Option<EmployeeSummary>,
    pub assistant: Option<EmployeeSummary>,
    pub substitute: Option<EmployeeSummary>,
}

impl CourseResponse {
    #[must_use]
    pub fn from_parts(
        course: &courses::Model,
        level: &academic_levels::Model,
        school_year: Option<&school_years::Model>,
        team: CourseTeam,
    ) -> Self {
        Self {
            id: course.id,
            school_year_id: course.school_year_id,
            academic_level_id: course.academic_level_id,
            section: course.section.clone(),
            homeroom_teacher_id: course.homeroom_teacher_id,
            assistant_teacher_id: course.assistant_teacher_id,
            substitute_teacher_id: course.substitute_teacher_id,
            max_capacity: course.max_capacity,
            grading_regime: regime_to_str(level.grading_regime).to_string(),
            school_year: school_year.map(SchoolYearSummary::from),
            academic_level: AcademicLevelSummary::from(level),
            homeroom_teacher: team.homeroom,
            assistant_teacher: team.assistant,
            substitute_teacher: team.substitute,
            copied_from_course_id: None,
            copied_course_subjects: 0,
            populated_course_subjects: 0,
        }
    }
}

/// Query string de `GET /api/v1/courses`.
#[derive(Debug, Deserialize)]
pub struct ListCoursesQuery {
    pub school_year_id: Option<Uuid>,
    pub academic_level_id: Option<Uuid>,
    pub homeroom_teacher_id: Option<Uuid>,
    #[serde(flatten)]
    pub pagination: PaginationQuery,
}

// =============================================================================
// Course subjects
// =============================================================================

/// Payload de `POST /api/v1/courses/{course_id}/subjects`.
///
/// `teacher_employee_id` es opcional: si viene, se crea la asignación explícita
/// con `teacher_role` (default `primary`). Si no viene y el curso es de
/// Preescolar/Primaria con materia regular y Docente de Aula, el servicio
/// auto-asigna al docente de aula.
///
/// `propagate_to_siblings` replica el alta en las demás secciones del mismo
/// `(año, nivel)` para mantener alineado el pensum del grado.
#[derive(Debug, Deserialize)]
pub struct CreateCourseSubjectRequest {
    pub subject_id: Uuid,
    #[serde(default)]
    pub weekly_hours: i16,
    pub report_card_order: Option<i32>,
    pub teacher_employee_id: Option<Uuid>,
    pub teacher_role: Option<String>,
    #[serde(default)]
    pub propagate_to_siblings: bool,
}

impl CreateCourseSubjectRequest {
    /// Valida la forma del payload de materia de curso.
    ///
    /// # Errors
    ///
    /// Mensaje listo para `400 validation_error`.
    pub fn validate(&self) -> Result<(), String> {
        if self.weekly_hours < 0 {
            return Err("weekly_hours must be zero or greater".to_string());
        }
        validate_report_order(self.report_card_order)?;
        if let Some(role) = self.teacher_role.as_deref() {
            parse_teacher_role(role)?;
        }
        if self.teacher_employee_id.is_none() && self.teacher_role.is_some() {
            return Err("teacher_role requires teacher_employee_id".to_string());
        }
        Ok(())
    }
}

/// Payload de `PATCH /api/v1/courses/{course_id}/subjects/{course_subject_id}`.
#[derive(Debug, Default, Deserialize)]
pub struct UpdateCourseSubjectRequest {
    pub weekly_hours: Option<i16>,
    pub report_card_order: Option<i32>,
    /// Replica los cambios de horas/orden en las secciones hermanas.
    #[serde(default)]
    pub propagate_to_siblings: bool,
}

impl UpdateCourseSubjectRequest {
    /// Valida que haya al menos un campo y la forma de los presentes.
    ///
    /// # Errors
    ///
    /// Mensaje listo para `400 validation_error`.
    pub fn validate(&self) -> Result<(), String> {
        if self.weekly_hours.is_none() && self.report_card_order.is_none() {
            return Err("at least one field must be provided".to_string());
        }
        if let Some(weekly_hours) = self.weekly_hours
            && weekly_hours < 0
        {
            return Err("weekly_hours must be zero or greater".to_string());
        }
        validate_report_order(self.report_card_order)
    }
}

/// Query string de `DELETE /api/v1/courses/{course_id}/subjects/{id}`.
#[derive(Debug, Default, Deserialize)]
pub struct DeleteCourseSubjectQuery {
    /// Quita la materia también de las secciones hermanas.
    #[serde(default)]
    pub propagate_to_siblings: bool,
}

#[derive(Debug, Serialize)]
pub struct SubjectSummary {
    pub id: Uuid,
    pub code: Option<String>,
    pub name: String,
    pub is_specialty: bool,
}

impl From<&subjects::Model> for SubjectSummary {
    fn from(model: &subjects::Model) -> Self {
        Self {
            id: model.id,
            code: model.code.clone(),
            name: model.name.clone(),
            is_specialty: model.is_specialty,
        }
    }
}

#[derive(Debug, Serialize)]
pub struct CourseSubjectResponse {
    pub id: Uuid,
    pub course_id: Uuid,
    pub subject_id: Uuid,
    pub weekly_hours: i16,
    pub report_card_order: Option<i32>,
    /// Régimen derivado del curso → nivel → etapa.
    pub grading_regime: String,
    pub subject: SubjectSummary,
}

impl CourseSubjectResponse {
    #[must_use]
    pub fn from_parts(
        course_subject: &course_subjects::Model,
        subject: &subjects::Model,
        grading_regime: &str,
    ) -> Self {
        Self {
            id: course_subject.id,
            course_id: course_subject.course_id,
            subject_id: course_subject.subject_id,
            weekly_hours: course_subject.weekly_hours,
            report_card_order: course_subject.report_card_order,
            grading_regime: grading_regime.to_string(),
            subject: SubjectSummary::from(subject),
        }
    }
}

/// Resumen de materia de curso embebido en una asignación docente.
#[derive(Debug, Serialize)]
pub struct CourseSubjectSummary {
    pub id: Uuid,
    pub course_id: Uuid,
    pub subject_id: Uuid,
    pub subject_name: Option<String>,
    /// Curso al que pertenece la materia, con nivel y año legibles.
    pub course: Option<EnrollmentCourseSummary>,
}

impl CourseSubjectSummary {
    #[must_use]
    pub fn from_parts(
        course_subject: &course_subjects::Model,
        subject_name: Option<&str>,
        course: Option<EnrollmentCourseSummary>,
    ) -> Self {
        Self {
            id: course_subject.id,
            course_id: course_subject.course_id,
            subject_id: course_subject.subject_id,
            subject_name: subject_name.map(str::to_string),
            course,
        }
    }
}

// =============================================================================
// Teacher assignments
// =============================================================================

/// Payload de `POST /api/v1/teacher-assignments`.
#[derive(Debug, Deserialize)]
pub struct CreateTeacherAssignmentRequest {
    pub course_subject_id: Uuid,
    pub employee_id: Uuid,
    pub role: Option<String>,
    pub status: Option<String>,
    pub valid_from: Option<NaiveDate>,
    pub valid_until: Option<NaiveDate>,
    pub workload_percentage: Option<f64>,
}

impl CreateTeacherAssignmentRequest {
    /// Valida la forma del payload de asignación docente.
    ///
    /// # Errors
    ///
    /// Mensaje listo para `400 validation_error`.
    pub fn validate(&self) -> Result<(), String> {
        if let Some(role) = self.role.as_deref() {
            parse_teacher_role(role)?;
        }
        if let Some(status) = self.status.as_deref() {
            parse_teacher_status(status)?;
        }
        validate_workload(self.workload_percentage)?;
        validate_assignment_dates(self.valid_from, self.valid_until)
    }
}

/// Payload de `PATCH /api/v1/teacher-assignments/{id}`.
#[derive(Debug, Default, Deserialize)]
pub struct UpdateTeacherAssignmentRequest {
    pub role: Option<String>,
    pub status: Option<String>,
    pub valid_from: Option<NaiveDate>,
    pub valid_until: Option<NaiveDate>,
    pub workload_percentage: Option<f64>,
}

impl UpdateTeacherAssignmentRequest {
    /// Valida que haya al menos un campo y la forma de los presentes.
    ///
    /// # Errors
    ///
    /// Mensaje listo para `400 validation_error`.
    pub fn validate(&self) -> Result<(), String> {
        if self.role.is_none()
            && self.status.is_none()
            && self.valid_from.is_none()
            && self.valid_until.is_none()
            && self.workload_percentage.is_none()
        {
            return Err("at least one field must be provided".to_string());
        }
        if let Some(role) = self.role.as_deref() {
            parse_teacher_role(role)?;
        }
        if let Some(status) = self.status.as_deref() {
            parse_teacher_status(status)?;
        }
        validate_workload(self.workload_percentage)?;
        validate_assignment_dates(self.valid_from, self.valid_until)
    }
}

#[derive(Debug, Serialize)]
pub struct EmployeeSummary {
    pub id: Uuid,
    pub employee_code: Option<String>,
    pub employee_type: String,
    pub first_names: Option<String>,
    pub last_names: Option<String>,
}

impl EmployeeSummary {
    #[must_use]
    pub fn from_parts(model: &employees::Model, person: Option<&people::Model>) -> Self {
        Self {
            id: model.id,
            employee_code: model.employee_code.clone(),
            employee_type: crate::views::directory::employee_type_to_str(model.employee_type)
                .to_string(),
            first_names: person.map(|person| person.first_names.clone()),
            last_names: person.map(|person| person.last_names.clone()),
        }
    }
}

impl From<&employees::Model> for EmployeeSummary {
    fn from(model: &employees::Model) -> Self {
        Self::from_parts(model, None)
    }
}

#[derive(Debug, Serialize)]
pub struct TeacherAssignmentResponse {
    pub id: Uuid,
    pub course_subject_id: Uuid,
    pub employee_id: Uuid,
    pub role: String,
    pub status: String,
    pub valid_from: Option<NaiveDate>,
    pub valid_until: Option<NaiveDate>,
    pub workload_percentage: String,
    pub course_subject: Option<CourseSubjectSummary>,
    pub employee: Option<EmployeeSummary>,
}

impl TeacherAssignmentResponse {
    #[must_use]
    pub fn from_parts(
        assignment: &teacher_assignments::Model,
        course_subject: Option<CourseSubjectSummary>,
        employee: Option<EmployeeSummary>,
    ) -> Self {
        Self {
            id: assignment.id,
            course_subject_id: assignment.course_subject_id,
            employee_id: assignment.employee_id,
            role: teacher_role_to_str(assignment.role).to_string(),
            status: teacher_status_to_str(assignment.status).to_string(),
            valid_from: assignment.valid_from,
            valid_until: assignment.valid_until,
            workload_percentage: format!("{:.2}", assignment.workload_percentage),
            course_subject,
            employee,
        }
    }
}

/// Query string de `GET /api/v1/teacher-assignments`.
#[derive(Debug, Deserialize)]
pub struct ListTeacherAssignmentsQuery {
    pub course_subject_id: Option<Uuid>,
    pub employee_id: Option<Uuid>,
    #[serde(flatten)]
    pub pagination: PaginationQuery,
}

// =============================================================================
// Specialist assignments (especialista del año)
// =============================================================================

/// Payload de `POST /api/v1/specialist-assignments`.
#[derive(Debug, Deserialize)]
pub struct CreateSpecialistAssignmentRequest {
    pub school_year_id: Uuid,
    pub subject_id: Uuid,
    pub employee_id: Uuid,
}

/// Query string de `GET /api/v1/specialist-assignments`.
#[derive(Debug, Deserialize)]
pub struct ListSpecialistAssignmentsQuery {
    pub school_year_id: Option<Uuid>,
    #[serde(flatten)]
    pub pagination: PaginationQuery,
}

/// Query string de `DELETE /api/v1/specialist-assignments`.
#[derive(Debug, Deserialize)]
pub struct DeleteSpecialistAssignmentQuery {
    pub school_year_id: Uuid,
    pub subject_id: Uuid,
    pub employee_id: Uuid,
}

/// Query string de `GET /api/v1/specialist-assignments/available-teachers`.
#[derive(Debug, Deserialize)]
pub struct AvailableTeachersQuery {
    pub school_year_id: Uuid,
    /// `homeroom` o `specialist`; ambos usan la misma unión de exclusiones.
    #[serde(rename = "for")]
    pub for_role: Option<String>,
    /// Curso en edición: su Docente Guía actual sigue siendo elegible.
    pub exclude_course_id: Option<Uuid>,
}

/// Especialista del año agrupado por `(materia, docente)`.
#[derive(Debug, Serialize)]
pub struct SpecialistAssignmentResponse {
    pub subject: SubjectSummary,
    pub employee: EmployeeSummary,
    /// Cantidad de cursos/secciones del año que atiende.
    pub course_subjects: usize,
}

// =============================================================================
// Enrollments
// =============================================================================

/// Payload de `POST /api/v1/enrollments`.
///
/// `school_year_id` es opcional: se deriva del curso. Si se envía, debe
/// coincidir con el año del curso.
#[derive(Debug, Deserialize)]
pub struct CreateEnrollmentRequest {
    pub student_id: Uuid,
    pub course_id: Uuid,
    pub school_year_id: Option<Uuid>,
    pub enrollment_date: Option<NaiveDate>,
}

#[derive(Debug, Default, Deserialize)]
pub struct UpdateEnrollmentRequest {
    pub status: Option<String>,
    pub withdrawal_date: Option<NaiveDate>,
}

impl UpdateEnrollmentRequest {
    /// Valida que haya al menos un campo y el estado sea oficial.
    ///
    /// # Errors
    ///
    /// Mensaje listo para `400 validation_error`.
    pub fn validate(&self) -> Result<(), String> {
        if self.status.is_none() && self.withdrawal_date.is_none() {
            return Err("at least one field must be provided".to_string());
        }
        if let Some(status) = self.status.as_deref() {
            parse_enrollment_status(status)?;
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct EnrollmentStudentSummary {
    pub id: Uuid,
    pub student_code: Option<String>,
    pub first_names: Option<String>,
    pub last_names: Option<String>,
}

impl EnrollmentStudentSummary {
    #[must_use]
    pub fn from_parts(model: &students::Model, person: Option<&people::Model>) -> Self {
        Self {
            id: model.id,
            student_code: model.student_code.clone(),
            first_names: person.map(|person| person.first_names.clone()),
            last_names: person.map(|person| person.last_names.clone()),
        }
    }
}

impl From<&students::Model> for EnrollmentStudentSummary {
    fn from(model: &students::Model) -> Self {
        Self::from_parts(model, None)
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct EnrollmentCourseSummary {
    pub id: Uuid,
    pub section: String,
    pub school_year_id: Uuid,
    pub academic_level_id: Uuid,
    /// Nivel académico legible (p. ej. `4.to Grado`).
    pub academic_level_name: Option<String>,
    /// Año escolar legible (p. ej. `Año Escolar 2026-2027`).
    pub school_year_name: Option<String>,
}

impl EnrollmentCourseSummary {
    #[must_use]
    pub fn from_parts(
        course: &courses::Model,
        academic_level_name: Option<&str>,
        school_year_name: Option<&str>,
    ) -> Self {
        Self {
            id: course.id,
            section: course.section.clone(),
            school_year_id: course.school_year_id,
            academic_level_id: course.academic_level_id,
            academic_level_name: academic_level_name.map(str::to_string),
            school_year_name: school_year_name.map(str::to_string),
        }
    }
}

impl From<&courses::Model> for EnrollmentCourseSummary {
    fn from(model: &courses::Model) -> Self {
        Self::from_parts(model, None, None)
    }
}

#[derive(Debug, Serialize)]
pub struct EnrollmentResponse {
    pub id: Uuid,
    pub student_id: Uuid,
    pub school_year_id: Uuid,
    pub course_id: Uuid,
    pub status: String,
    pub enrollment_date: NaiveDate,
    pub withdrawal_date: Option<NaiveDate>,
    pub student: Option<EnrollmentStudentSummary>,
    pub course: Option<EnrollmentCourseSummary>,
}

impl EnrollmentResponse {
    #[must_use]
    pub fn from_parts(
        enrollment: &enrollments::Model,
        student: Option<EnrollmentStudentSummary>,
        course: Option<EnrollmentCourseSummary>,
    ) -> Self {
        Self {
            id: enrollment.id,
            student_id: enrollment.student_id,
            school_year_id: enrollment.school_year_id,
            course_id: enrollment.course_id,
            status: enrollment_status_to_str(enrollment.status).to_string(),
            enrollment_date: enrollment.enrollment_date,
            withdrawal_date: enrollment.withdrawal_date,
            student,
            course,
        }
    }
}

/// Query string de `GET /api/v1/enrollments`.
#[derive(Debug, Deserialize)]
pub struct ListEnrollmentsQuery {
    pub student_id: Option<Uuid>,
    pub school_year_id: Option<Uuid>,
    pub course_id: Option<Uuid>,
    pub status: Option<String>,
    #[serde(flatten)]
    pub pagination: PaginationQuery,
}
