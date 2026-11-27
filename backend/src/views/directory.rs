//! Contratos del directorio: DTOs de entrada y salida.
//!
//! Espejo HTTP del dominio `people`/`employees`/`students`/`guardians`/
//! `student_guardians`. Igual que en el calendario, los enums de SeaORM se
//! traducen a los valores estables de la base (`V`, `E`, `P`, `director`,
//! `mother`, …) con helpers `*_to_str`/`parse_*`.

use chrono::{Datelike, NaiveDate, Utc};
use loco_rs::model::query::PaginationQuery;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::models::_entities::{
    employees, guardians,
    sea_orm_active_enums::{DocumentType, EmployeeType, GenderType, GuardianRelationshipType},
    student_guardians, students,
};
use crate::models::people;
use crate::models::users as user_rules;
use crate::views::enrollments::EnrollmentResponse;
use crate::views::users::UserResponse;

// =============================================================================
// Helpers enum <-> string
// =============================================================================

#[must_use]
pub fn document_type_to_str(document_type: DocumentType) -> &'static str {
    match document_type {
        DocumentType::V => "V",
        DocumentType::E => "E",
        DocumentType::P => "P",
    }
}

/// Traduce el `document_type` recibido por la API al enum de base de datos.
///
/// # Errors
///
/// Cuando el valor no es uno de los tipos oficiales (`V`, `E`, `P`).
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
pub fn gender_to_str(gender: GenderType) -> &'static str {
    match gender {
        GenderType::Male => "male",
        GenderType::Female => "female",
        GenderType::Other => "other",
        GenderType::Unspecified => "unspecified",
    }
}

/// Traduce el `gender` recibido por la API al enum de base de datos.
///
/// # Errors
///
/// Cuando el valor no es un género oficial.
pub fn parse_gender(raw: &str) -> Result<GenderType, String> {
    match raw.trim().to_lowercase().as_str() {
        "male" => Ok(GenderType::Male),
        "female" => Ok(GenderType::Female),
        "other" => Ok(GenderType::Other),
        "unspecified" => Ok(GenderType::Unspecified),
        other => Err(format!(
            "invalid gender '{other}' (expected male, female, other or unspecified)"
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

/// Traduce el `employee_type` recibido por la API al enum de base de datos.
///
/// # Errors
///
/// Cuando el valor no es un tipo de empleado oficial.
pub fn parse_employee_type(raw: &str) -> Result<EmployeeType, String> {
    match raw.trim().to_lowercase().as_str() {
        "director" => Ok(EmployeeType::Director),
        "coordinator" => Ok(EmployeeType::Coordinator),
        "teacher" => Ok(EmployeeType::Teacher),
        "administrative" => Ok(EmployeeType::Administrative),
        other => Err(format!(
            "invalid employee_type '{other}' (expected director, coordinator, teacher or administrative)"
        )),
    }
}

#[must_use]
pub fn relationship_to_str(relationship: GuardianRelationshipType) -> &'static str {
    match relationship {
        GuardianRelationshipType::Mother => "mother",
        GuardianRelationshipType::Father => "father",
        GuardianRelationshipType::Grandparent => "grandparent",
        GuardianRelationshipType::Sibling => "sibling",
        GuardianRelationshipType::Tutor => "tutor",
        GuardianRelationshipType::Other => "other",
    }
}

/// Traduce el `relationship` recibido por la API al enum de base de datos.
///
/// # Errors
///
/// Cuando el valor no es un parentesco oficial.
pub fn parse_relationship(raw: &str) -> Result<GuardianRelationshipType, String> {
    match raw.trim().to_lowercase().as_str() {
        "mother" => Ok(GuardianRelationshipType::Mother),
        "father" => Ok(GuardianRelationshipType::Father),
        "grandparent" => Ok(GuardianRelationshipType::Grandparent),
        "sibling" => Ok(GuardianRelationshipType::Sibling),
        "tutor" => Ok(GuardianRelationshipType::Tutor),
        "other" => Ok(GuardianRelationshipType::Other),
        other => Err(format!(
            "invalid relationship '{other}' (expected mother, father, grandparent, sibling, tutor or other)"
        )),
    }
}

// =============================================================================
// Validación de forma compartida
// =============================================================================

/// Valida nombres y apellidos: obligatorios, no vacíos y de máximo 100
/// caracteres (largo de columna).
///
/// # Errors
///
/// Mensaje listo para `400 validation_error`.
pub fn validate_names(first_names: &str, last_names: &str) -> Result<(), String> {
    if first_names.trim().is_empty() || last_names.trim().is_empty() {
        return Err("first_names and last_names are required".to_string());
    }
    if first_names.trim().chars().count() > 100 || last_names.trim().chars().count() > 100 {
        return Err("first_names and last_names must be at most 100 characters".to_string());
    }
    Ok(())
}

/// Edad cumplida en `reference` (meses y día incluidos).
fn age_years(birth: NaiveDate, reference: NaiveDate) -> i32 {
    let mut age = reference.year() - birth.year();
    if (reference.month(), reference.day()) < (birth.month(), birth.day()) {
        age -= 1;
    }
    age
}

/// `birth_date` nunca futura (ADR-0024).
pub fn validate_birth_date_not_future(birth: Option<NaiveDate>) -> Result<(), String> {
    if birth.is_some_and(|date| date > Utc::now().date_naive()) {
        return Err("birth_date must not be in the future".to_string());
    }
    Ok(())
}

/// `admission_date` y `hired_on` como máximo un año en el futuro (ADR-0024).
pub fn validate_date_not_too_far(date: Option<NaiveDate>, field: &str) -> Result<(), String> {
    if let Some(date) = date {
        let today = Utc::now().date_naive();
        let limit = today
            .with_year(today.year() + 1)
            .unwrap_or_else(|| today + chrono::Duration::days(366));
        if date > limit {
            return Err(format!(
                "{field} must not be more than one year in the future"
            ));
        }
    }
    Ok(())
}

/// Estudiantes: entre 2 y 18 años cumplidos (1.er Nivel desde los 2 años).
pub fn validate_student_birth_date(birth: Option<NaiveDate>) -> Result<(), String> {
    validate_birth_date_not_future(birth)?;
    if let Some(birth) = birth {
        let age = age_years(birth, Utc::now().date_naive());
        if !(2..=18).contains(&age) {
            return Err("student birth_date must be between 2 and 18 years ago".to_string());
        }
    }
    Ok(())
}

/// Empleados: al menos 18 años en `hired_on`, o hoy si no hay fecha.
pub fn validate_employee_birth_date(
    birth: Option<NaiveDate>,
    hired_on: Option<NaiveDate>,
) -> Result<(), String> {
    validate_birth_date_not_future(birth)?;
    if let Some(birth) = birth {
        let reference = hired_on.unwrap_or_else(|| Utc::now().date_naive());
        if age_years(birth, reference) < 18 {
            return Err("employee must be at least 18 years old when hired".to_string());
        }
    }
    Ok(())
}

/// Teléfono: 7–15 dígitos, separadores `-`, `.` o espacio y `+` solo al inicio.
/// Se conserva el texto escrito (`trim`) por compatibilidad con datos y tests
/// existentes (`0424-1234567`, `0414-123.1234`, `+58 414-123.1234`) — ADR-0024.
pub fn validate_phone(phone: Option<&str>) -> Result<(), String> {
    if let Some(phone) = phone {
        let trimmed = phone.trim();
        if trimmed.is_empty() {
            return Ok(());
        }
        if trimmed.chars().count() > 30 {
            return Err("phone must be at most 30 characters".to_string());
        }
        if !trimmed
            .chars()
            .all(|c| c.is_ascii_digit() || matches!(c, '-' | '.' | ' ' | '+'))
            || trimmed.find('+').is_some_and(|index| index != 0)
        {
            return Err("invalid phone format".to_string());
        }
        let digits = trimmed.chars().filter(char::is_ascii_digit).count();
        if !(7..=15).contains(&digits) {
            return Err("phone must have between 7 and 15 digits".to_string());
        }
    }
    Ok(())
}

/// Valida el par documento: ambos o ninguno, tipo oficial y número no vacío
/// tras normalizar (V/E solo dígitos; P mayúsculas), con máximo 30 caracteres.
///
/// # Errors
///
/// Mensaje listo para `400 validation_error`.
pub fn validate_document_pair(
    document_type: Option<&str>,
    document_number: Option<&str>,
) -> Result<(), String> {
    match (document_type, document_number) {
        (None, None) => Ok(()),
        (Some(document_type), Some(document_number)) => {
            let parsed = parse_document_type(document_type)?;
            let normalized = people::normalize_document(parsed, document_number);
            if normalized.is_empty() {
                return Err("document_number must not be empty".to_string());
            }
            if normalized.chars().count() > 30 {
                return Err("document_number must be at most 30 characters".to_string());
            }
            Ok(())
        }
        _ => Err("document_type and document_number must be provided together".to_string()),
    }
}

/// Valida el documento obligatorio del alta completa de empleado: ambos campos
/// presentes, no vacíos y con el formato ya normalizado por
/// `validate_document_pair`. Los estudiantes siguen usando el par opcional.
///
/// # Errors
///
/// Mensaje listo para `400 validation_error`.
pub fn validate_required_document_pair(
    document_type: Option<&str>,
    document_number: Option<&str>,
) -> Result<(), String> {
    let document_type = document_type
        .filter(|value| !value.trim().is_empty())
        .ok_or_else(|| "document_type is required".to_string())?;
    let document_number = document_number
        .filter(|value| !value.trim().is_empty())
        .ok_or_else(|| "document_number is required".to_string())?;
    validate_document_pair(Some(document_type), Some(document_number))
}

/// Deserializa una fecha opcional con semántica tri-state en los `PATCH`:
///
/// * campo ausente → `None` (no tocar),
/// * `null` explícito → `Some(None)` (limpiar la fecha),
/// * `"YYYY-MM-DD"` → `Some(Some(fecha))` (fijar la fecha).
pub mod serde_optional_date {
    use chrono::NaiveDate;
    use serde::{Deserialize, Deserializer};

    /// # Errors
    ///
    /// Cuando el valor no es `null` ni una fecha `YYYY-MM-DD` válida.
    pub fn deserialize<'de, D>(deserializer: D) -> Result<Option<Option<NaiveDate>>, D::Error>
    where
        D: Deserializer<'de>,
    {
        Option::<NaiveDate>::deserialize(deserializer).map(Some)
    }
}

/// Valida un email de contacto (no es la credencial de acceso).
///
/// # Errors
///
/// Mensaje listo para `400 validation_error`.
pub fn validate_contact_email(email: &str) -> Result<(), String> {
    let trimmed = email.trim();
    let valid = trimmed.len() <= 254
        && !trimmed.chars().any(char::is_whitespace)
        && trimmed
            .split_once('@')
            .is_some_and(|(local, domain)| !local.is_empty() && domain.contains('.'));
    if valid {
        Ok(())
    } else {
        Err("invalid email format".to_string())
    }
}

// =============================================================================
// Personas
// =============================================================================

/// Datos de persona para crear (suelta o anidada en empleado/estudiante/
/// representante). El documento se normaliza antes de persistir.
#[derive(Debug, Deserialize)]
pub struct PersonInput {
    pub first_names: String,
    pub last_names: String,
    pub document_type: Option<String>,
    pub document_number: Option<String>,
    pub birth_date: Option<NaiveDate>,
    pub gender: Option<String>,
    pub address: Option<String>,
    pub phone: Option<String>,
    pub email: Option<String>,
}

impl PersonInput {
    /// Valida la forma del payload de persona.
    ///
    /// # Errors
    ///
    /// Mensaje listo para `400 validation_error`.
    pub fn validate(&self) -> Result<(), String> {
        validate_names(&self.first_names, &self.last_names)?;
        validate_document_pair(
            self.document_type.as_deref(),
            self.document_number.as_deref(),
        )?;
        validate_birth_date_not_future(self.birth_date)?;
        if let Some(gender) = self.gender.as_deref() {
            parse_gender(gender)?;
        }
        validate_phone(self.phone.as_deref())?;
        if let Some(email) = self.email.as_deref()
            && !email.trim().is_empty()
        {
            validate_contact_email(email)?;
        }
        Ok(())
    }
}

#[derive(Debug, Serialize)]
pub struct PersonResponse {
    pub id: Uuid,
    pub first_names: String,
    pub last_names: String,
    pub document_type: Option<String>,
    pub document_number: Option<String>,
    pub birth_date: Option<NaiveDate>,
    pub gender: String,
    pub address: Option<String>,
    pub phone: Option<String>,
    pub email: Option<String>,
}

impl From<&people::Model> for PersonResponse {
    fn from(model: &people::Model) -> Self {
        Self {
            id: model.id,
            first_names: model.first_names.clone(),
            last_names: model.last_names.clone(),
            document_type: model
                .document_type
                .map(document_type_to_str)
                .map(str::to_string),
            document_number: model.document_number.clone(),
            birth_date: model.birth_date,
            gender: gender_to_str(model.gender).to_string(),
            address: model.address.clone(),
            phone: model.phone.clone(),
            email: model.email.clone(),
        }
    }
}

impl From<people::Model> for PersonResponse {
    fn from(model: people::Model) -> Self {
        Self::from(&model)
    }
}

/// Payload de `PATCH /api/v1/people/{id}`.
///
/// Todos los campos son opcionales; el servicio exige al menos uno. El
/// documento es opcional: las personas sin cédula pueden editar nombre o
/// teléfono sin enviarlo. Si se envía, `document_type` y `document_number`
/// deben venir juntos (XOR) y se normalizan en el servicio.
/// `email: Some("")` borra el email de contacto. `birth_date: null` limpia la
/// fecha; omitirla la deja intacta.
#[derive(Debug, Default, Deserialize)]
pub struct UpdatePersonRequest {
    pub first_names: Option<String>,
    pub last_names: Option<String>,
    pub document_type: Option<String>,
    pub document_number: Option<String>,
    #[serde(default, deserialize_with = "serde_optional_date::deserialize")]
    pub birth_date: Option<Option<NaiveDate>>,
    pub gender: Option<String>,
    pub address: Option<String>,
    pub phone: Option<String>,
    pub email: Option<String>,
}

impl UpdatePersonRequest {
    /// Valida que haya al menos un campo y la forma de los presentes.
    ///
    /// # Errors
    ///
    /// Mensaje listo para `400 validation_error`.
    pub fn validate(&self) -> Result<(), String> {
        if self.first_names.is_none()
            && self.last_names.is_none()
            && self.document_type.is_none()
            && self.document_number.is_none()
            && self.birth_date.is_none()
            && self.gender.is_none()
            && self.address.is_none()
            && self.phone.is_none()
            && self.email.is_none()
        {
            return Err("at least one field must be provided".to_string());
        }
        validate_document_pair(
            self.document_type.as_deref(),
            self.document_number.as_deref(),
        )?;
        if let Some(first_names) = self.first_names.as_deref()
            && (first_names.trim().is_empty() || first_names.trim().chars().count() > 100)
        {
            return Err("first_names must be between 1 and 100 characters".to_string());
        }
        if let Some(last_names) = self.last_names.as_deref()
            && (last_names.trim().is_empty() || last_names.trim().chars().count() > 100)
        {
            return Err("last_names must be between 1 and 100 characters".to_string());
        }
        if let Some(gender) = self.gender.as_deref() {
            parse_gender(gender)?;
        }
        validate_phone(self.phone.as_deref())?;
        if let Some(email) = self.email.as_deref()
            && !email.trim().is_empty()
        {
            validate_contact_email(email)?;
        }
        Ok(())
    }
}

// =============================================================================
// Empleados
// =============================================================================

/// Crear empleado. Debe enviarse exactamente uno de `person_id` (persona
/// existente) o `person` (persona nueva en la misma transacción).
#[derive(Debug, Deserialize)]
pub struct CreateEmployeeRequest {
    pub person_id: Option<Uuid>,
    pub person: Option<PersonInput>,
    pub employee_code: Option<String>,
    pub employee_type: String,
    pub position: Option<String>,
    pub specialty: Option<String>,
    pub hired_on: Option<NaiveDate>,
}

impl CreateEmployeeRequest {
    /// Valida la forma del payload de empleado.
    ///
    /// # Errors
    ///
    /// Mensaje listo para `400 validation_error`.
    pub fn validate(&self) -> Result<(), String> {
        validate_person_source(self.person_id, self.person.as_ref())?;
        parse_employee_type(&self.employee_type)?;
        if let Some(code) = self.employee_code.as_deref()
            && code.trim().chars().count() > 30
        {
            return Err("employee_code must be at most 30 characters".to_string());
        }
        if let Some(position) = self.position.as_deref()
            && position.trim().chars().count() > 100
        {
            return Err("position must be at most 100 characters".to_string());
        }
        if let Some(specialty) = self.specialty.as_deref()
            && specialty.trim().chars().count() > 150
        {
            return Err("specialty must be at most 150 characters".to_string());
        }
        validate_date_not_too_far(self.hired_on, "hired_on")
    }
}

/// Payload de `PATCH /api/v1/employees/{id}`. Todos opcionales; el servicio
/// exige al menos uno. `None` deja el campo intacto; `ended_on: null` lo
/// limpia (permite reactivar al empleado).
#[derive(Debug, Default, Deserialize)]
pub struct UpdateEmployeeRequest {
    pub employee_code: Option<String>,
    pub employee_type: Option<String>,
    pub position: Option<String>,
    pub specialty: Option<String>,
    pub hired_on: Option<NaiveDate>,
    #[serde(default, deserialize_with = "serde_optional_date::deserialize")]
    pub ended_on: Option<Option<NaiveDate>>,
}

impl UpdateEmployeeRequest {
    /// Valida que haya al menos un campo y la forma de los presentes.
    ///
    /// # Errors
    ///
    /// Mensaje listo para `400 validation_error`.
    pub fn validate(&self) -> Result<(), String> {
        if self.employee_code.is_none()
            && self.employee_type.is_none()
            && self.position.is_none()
            && self.specialty.is_none()
            && self.hired_on.is_none()
            && self.ended_on.is_none()
        {
            return Err("at least one field must be provided".to_string());
        }
        if let Some(employee_type) = self.employee_type.as_deref() {
            parse_employee_type(employee_type)?;
        }
        if let Some(code) = self.employee_code.as_deref()
            && code.trim().chars().count() > 30
        {
            return Err("employee_code must be at most 30 characters".to_string());
        }
        if let Some(position) = self.position.as_deref()
            && position.trim().chars().count() > 100
        {
            return Err("position must be at most 100 characters".to_string());
        }
        if let Some(specialty) = self.specialty.as_deref()
            && specialty.trim().chars().count() > 150
        {
            return Err("specialty must be at most 150 characters".to_string());
        }
        validate_date_not_too_far(self.hired_on, "hired_on")?;
        if let Some(Some(ended)) = self.ended_on {
            validate_date_not_too_far(Some(ended), "ended_on")?;
        }
        Ok(())
    }
}

#[derive(Debug, Serialize)]
pub struct EmployeeResponse {
    pub id: Uuid,
    pub person_id: Uuid,
    pub employee_code: Option<String>,
    pub employee_type: String,
    pub position: Option<String>,
    pub specialty: Option<String>,
    pub hired_on: Option<NaiveDate>,
    pub ended_on: Option<NaiveDate>,
    pub person: PersonResponse,
    /// Indica si el empleado tiene cuenta de acceso (solo se calcula en el
    /// listado; `false` en el alta y en el detalle).
    pub has_user: bool,
    /// `true` cuando la cuenta vinculada está activa.
    pub user_active: bool,
}

impl EmployeeResponse {
    #[must_use]
    pub fn from_parts(employee: &employees::Model, person: &people::Model) -> Self {
        Self {
            id: employee.id,
            person_id: employee.person_id,
            employee_code: employee.employee_code.clone(),
            employee_type: employee_type_to_str(employee.employee_type).to_string(),
            position: employee.position.clone(),
            specialty: employee.specialty.clone(),
            hired_on: employee.hired_on,
            ended_on: employee.ended_on,
            person: PersonResponse::from(person),
            has_user: false,
            user_active: false,
        }
    }
}

/// Query string de `GET /api/v1/employees`: filtro opcional por tipo,
/// búsqueda libre y paginación Loco (`page`/`page_size`).
#[derive(Debug, Deserialize)]
pub struct ListEmployeesQuery {
    pub employee_type: Option<String>,
    pub q: Option<String>,
    #[serde(flatten)]
    pub pagination: PaginationQuery,
}

// =============================================================================
// Estudiantes
// =============================================================================

/// Crear estudiante. Debe enviarse exactamente uno de `person_id` o `person`.
#[derive(Debug, Deserialize)]
pub struct CreateStudentRequest {
    pub person_id: Option<Uuid>,
    pub person: Option<PersonInput>,
    /// Opcional: si no viene o viene vacío, el servicio lo autogenera.
    #[serde(default)]
    pub student_code: Option<String>,
    pub admission_date: Option<NaiveDate>,
}

impl CreateStudentRequest {
    /// Valida la forma del payload de estudiante.
    ///
    /// # Errors
    ///
    /// Mensaje listo para `400 validation_error`.
    pub fn validate(&self) -> Result<(), String> {
        validate_person_source(self.person_id, self.person.as_ref())?;
        if let Some(code) = self.student_code.as_deref()
            && code.trim().chars().count() > 50
        {
            return Err("student_code must be at most 50 characters".to_string());
        }
        validate_date_not_too_far(self.admission_date, "admission_date")
    }
}

/// Payload de `PATCH /api/v1/students/{id}`. Todos opcionales; el servicio
/// exige al menos uno. `None` deja el campo intacto; `null` en una fecha la
/// limpia.
#[derive(Debug, Default, Deserialize)]
pub struct UpdateStudentRequest {
    pub student_code: Option<String>,
    #[serde(default, deserialize_with = "serde_optional_date::deserialize")]
    pub admission_date: Option<Option<NaiveDate>>,
    #[serde(default, deserialize_with = "serde_optional_date::deserialize")]
    pub exit_date: Option<Option<NaiveDate>>,
}

impl UpdateStudentRequest {
    /// Valida que haya al menos un campo y la forma de los presentes.
    ///
    /// # Errors
    ///
    /// Mensaje listo para `400 validation_error`.
    pub fn validate(&self) -> Result<(), String> {
        if self.student_code.is_none() && self.admission_date.is_none() && self.exit_date.is_none()
        {
            return Err("at least one field must be provided".to_string());
        }
        if let Some(code) = self.student_code.as_deref()
            && code.trim().chars().count() > 50
        {
            return Err("student_code must be at most 50 characters".to_string());
        }
        if let Some(Some(admission)) = self.admission_date {
            validate_date_not_too_far(Some(admission), "admission_date")?;
        }
        Ok(())
    }
}

#[derive(Debug, Serialize)]
pub struct StudentResponse {
    pub id: Uuid,
    pub person_id: Uuid,
    pub student_code: Option<String>,
    pub admission_date: Option<NaiveDate>,
    pub exit_date: Option<NaiveDate>,
    pub person: PersonResponse,
    /// Curso de la matrícula vigente en el año resuelto. Solo se rellena en
    /// `GET /students`; se omite en el detalle y en las altas para no romper el
    /// contrato existente.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub current_course: Option<CourseRef>,
    /// Representante primario del estudiante. Mismo criterio aditivo.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub primary_guardian: Option<GuardianRef>,
}

impl StudentResponse {
    #[must_use]
    pub fn from_parts(student: &students::Model, person: &people::Model) -> Self {
        Self {
            id: student.id,
            person_id: student.person_id,
            student_code: student.student_code.clone(),
            admission_date: student.admission_date,
            exit_date: student.exit_date,
            person: PersonResponse::from(person),
            current_course: None,
            primary_guardian: None,
        }
    }
}

/// Curso resumido que acompaña a cada item del listado de estudiantes.
#[derive(Debug, Clone, Serialize)]
pub struct CourseRef {
    pub id: Uuid,
    pub level_name: String,
    pub section: String,
}

/// Representante primario resumido del listado de estudiantes.
#[derive(Debug, Clone, Serialize)]
pub struct GuardianRef {
    pub id: Uuid,
    pub first_names: String,
    pub last_names: String,
    pub relationship: String,
    pub document_number: Option<String>,
}

/// Query string de `GET /api/v1/students`.
#[derive(Debug, Deserialize)]
pub struct ListStudentsQuery {
    pub q: Option<String>,
    pub school_year_id: Option<Uuid>,
    pub course_id: Option<Uuid>,
    pub enrollment_status: Option<String>,
    #[serde(flatten)]
    pub pagination: PaginationQuery,
}

/// Query string de `GET /api/v1/guardians`.
#[derive(Debug, Deserialize)]
pub struct ListGuardiansQuery {
    pub q: Option<String>,
    #[serde(flatten)]
    pub pagination: PaginationQuery,
}

// =============================================================================
// Representantes
// =============================================================================

/// Crear representante. Debe enviarse exactamente uno de `person_id` o
/// `person`.
#[derive(Debug, Deserialize)]
pub struct CreateGuardianRequest {
    pub person_id: Option<Uuid>,
    pub person: Option<PersonInput>,
    pub occupation: Option<String>,
}

impl CreateGuardianRequest {
    /// Valida la forma del payload de representante.
    ///
    /// # Errors
    ///
    /// Mensaje listo para `400 validation_error`.
    pub fn validate(&self) -> Result<(), String> {
        validate_person_source(self.person_id, self.person.as_ref())?;
        // Igual que en el alta de empleado: quien se da de alta nueva debe
        // traer cédula. Reutilizar una persona existente no la reenvía.
        if self.person_id.is_none()
            && let Some(person) = self.person.as_ref()
        {
            validate_required_document_pair(
                person.document_type.as_deref(),
                person.document_number.as_deref(),
            )?;
        }
        if let Some(occupation) = self.occupation.as_deref()
            && occupation.trim().chars().count() > 150
        {
            return Err("occupation must be at most 150 characters".to_string());
        }
        Ok(())
    }
}

/// Payload de `PATCH /api/v1/guardians/{id}`. Todos opcionales; el servicio
/// exige al menos uno.
#[derive(Debug, Default, Deserialize)]
pub struct UpdateGuardianRequest {
    pub occupation: Option<String>,
}

impl UpdateGuardianRequest {
    /// Valida que haya al menos un campo y la forma del presente.
    ///
    /// # Errors
    ///
    /// Mensaje listo para `400 validation_error`.
    pub fn validate(&self) -> Result<(), String> {
        let Some(occupation) = self.occupation.as_deref() else {
            return Err("at least one field must be provided".to_string());
        };
        if occupation.trim().chars().count() > 150 {
            return Err("occupation must be at most 150 characters".to_string());
        }
        Ok(())
    }
}

#[derive(Debug, Serialize)]
pub struct GuardianResponse {
    pub id: Uuid,
    pub person_id: Uuid,
    pub occupation: Option<String>,
    pub person: PersonResponse,
}

impl GuardianResponse {
    #[must_use]
    pub fn from_parts(guardian: &guardians::Model, person: &people::Model) -> Self {
        Self {
            id: guardian.id,
            person_id: guardian.person_id,
            occupation: guardian.occupation.clone(),
            person: PersonResponse::from(person),
        }
    }
}

// =============================================================================
// Perfiles vinculados de una persona
// =============================================================================

/// Resumen del perfil de empleado para `GET /api/v1/people/{id}/profiles`.
#[derive(Debug, Serialize)]
pub struct EmployeeProfileRef {
    pub id: Uuid,
    pub employee_code: Option<String>,
    pub employee_type: String,
    pub position: Option<String>,
}

/// Resumen del perfil de estudiante.
#[derive(Debug, Serialize)]
pub struct StudentProfileRef {
    pub id: Uuid,
    pub student_code: Option<String>,
}

/// Resumen del perfil de representante.
#[derive(Debug, Serialize)]
pub struct GuardianProfileRef {
    pub id: Uuid,
    pub occupation: Option<String>,
}

/// Respuesta de `GET /api/v1/people/{id}/profiles`: los perfiles activos que
/// cuelgan de la persona (cada uno es opcional).
#[derive(Debug, Serialize)]
pub struct PersonProfilesResponse {
    pub employee: Option<EmployeeProfileRef>,
    pub student: Option<StudentProfileRef>,
    pub guardian: Option<GuardianProfileRef>,
}

// =============================================================================
// Búsqueda de personas
// =============================================================================

/// Query string de `GET /api/v1/people/search`: documento exacto (tipo +
/// número) o búsqueda libre `q` (mínimo 3 caracteres), de forma excluyente.
#[derive(Debug, Deserialize)]
pub struct PeopleSearchQuery {
    pub document_type: Option<String>,
    pub document_number: Option<String>,
    pub q: Option<String>,
}

impl PeopleSearchQuery {
    /// Valida la forma excluyente de los parámetros.
    ///
    /// # Errors
    ///
    /// Mensaje listo para `400 validation_error`.
    pub fn validate(&self) -> Result<(), String> {
        let has_document = self.document_type.is_some() || self.document_number.is_some();
        let has_q = self.q.as_ref().is_some_and(|q| !q.trim().is_empty());
        match (has_document, has_q) {
            (true, true) | (false, false) => {
                Err("provide either document_type+document_number or q, not both".to_string())
            }
            (true, false) => validate_document_pair(
                self.document_type.as_deref(),
                self.document_number.as_deref(),
            ),
            (false, true) => {
                let q = self.q.as_deref().unwrap_or_default().trim();
                if q.chars().count() < 3 {
                    return Err("q must be at least 3 characters".to_string());
                }
                Ok(())
            }
        }
    }
}

/// Resultado de `GET /api/v1/people/search`: datos de la persona aplanados,
/// perfiles vinculados y cantidad de vínculos como representante.
#[derive(Debug, Serialize)]
pub struct PersonSearchHit {
    #[serde(flatten)]
    pub person: PersonResponse,
    pub profiles: PersonProfilesResponse,
    pub linked_students_count: u64,
}

/// Respuesta de `GET /api/v1/people/search`.
#[derive(Debug, Serialize)]
pub struct PeopleSearchResponse {
    pub items: Vec<PersonSearchHit>,
}

// =============================================================================
// Relación estudiante-representante
// =============================================================================

/// Payload de `POST /api/v1/students/{id}/guardians`.
#[derive(Debug, Deserialize)]
pub struct LinkGuardianRequest {
    pub guardian_id: Uuid,
    pub relationship: String,
    #[serde(default)]
    pub is_primary: bool,
    #[serde(default)]
    pub can_pick_up: bool,
    #[serde(default = "default_true")]
    pub receives_notifications: bool,
}

fn default_true() -> bool {
    true
}

impl LinkGuardianRequest {
    /// Valida el parentesco contra el enum oficial.
    ///
    /// # Errors
    ///
    /// Mensaje listo para `400 validation_error`.
    pub fn validate(&self) -> Result<(), String> {
        parse_relationship(&self.relationship)?;
        Ok(())
    }
}

#[derive(Debug, Serialize)]
pub struct StudentGuardianResponse {
    pub id: Uuid,
    pub student_id: Uuid,
    pub guardian_id: Uuid,
    pub relationship: String,
    pub is_primary: bool,
    pub can_pick_up: bool,
    pub receives_notifications: bool,
}

impl From<&student_guardians::Model> for StudentGuardianResponse {
    fn from(model: &student_guardians::Model) -> Self {
        Self {
            id: model.id,
            student_id: model.student_id,
            guardian_id: model.guardian_id,
            relationship: relationship_to_str(model.relationship).to_string(),
            is_primary: model.is_primary,
            can_pick_up: model.can_pick_up,
            receives_notifications: model.receives_notifications,
        }
    }
}

impl From<student_guardians::Model> for StudentGuardianResponse {
    fn from(model: student_guardians::Model) -> Self {
        Self::from(&model)
    }
}

fn validate_person_source(
    person_id: Option<Uuid>,
    person: Option<&PersonInput>,
) -> Result<(), String> {
    match (person_id, person) {
        (Some(_), Some(_)) => Err("provide either person_id or person, not both".to_string()),
        (None, None) => Err("either person_id or person must be provided".to_string()),
        (Some(_), None) => Ok(()),
        (None, Some(person)) => person.validate(),
    }
}

// =============================================================================
// Altas atómicas (Bloque 3)
// =============================================================================

/// Representante dentro del alta completa de estudiante. Debe enviarse
/// exactamente una de `guardian_id`, `person_id` o `person`.
#[derive(Debug, Deserialize)]
pub struct FullGuardianInput {
    pub guardian_id: Option<Uuid>,
    pub person_id: Option<Uuid>,
    pub person: Option<PersonInput>,
    pub occupation: Option<String>,
    pub relationship: String,
    #[serde(default)]
    pub is_primary: bool,
    #[serde(default)]
    pub can_pick_up: bool,
    #[serde(default = "default_true")]
    pub receives_notifications: bool,
}

impl FullGuardianInput {
    /// Valida la forma excluyente de la persona y el parentesco.
    ///
    /// # Errors
    ///
    /// Mensaje listo para `400 validation_error`.
    pub fn validate(&self) -> Result<(), String> {
        match (self.guardian_id, self.person_id, self.person.as_ref()) {
            (Some(_), None, None) | (None, Some(_), None) => {}
            (None, None, Some(person)) => {
                person.validate()?;
                // El representante nuevo exige el par tipo + número, como el
                // empleado nuevo. Los vinculados por id ya lo tienen en BD.
                validate_required_document_pair(
                    person.document_type.as_deref(),
                    person.document_number.as_deref(),
                )?;
            }
            _ => {
                return Err("provide exactly one of guardian_id, person_id or person".to_string());
            }
        }
        parse_relationship(&self.relationship)?;
        if let Some(occupation) = self.occupation.as_deref()
            && occupation.trim().chars().count() > 150
        {
            return Err("occupation must be at most 150 characters".to_string());
        }
        Ok(())
    }
}

/// Matrícula opcional dentro del alta completa de estudiante.
#[derive(Debug, Deserialize)]
pub struct FullEnrollmentInput {
    pub course_id: Uuid,
    pub enrollment_date: Option<NaiveDate>,
}

/// Payload de `POST /api/v1/students/full`.
#[derive(Debug, Deserialize)]
pub struct CreateStudentFullRequest {
    pub student: CreateStudentRequest,
    #[serde(default)]
    pub guardians: Vec<FullGuardianInput>,
    pub enrollment: Option<FullEnrollmentInput>,
}

impl CreateStudentFullRequest {
    /// Valida el estudiante y cada representante. La unicidad de primario se
    /// comprueba dentro de la transacción del servicio: dos `is_primary: true`
    /// responden `409 duplicate_primary_guardian` y revierten todo el payload.
    ///
    /// # Errors
    ///
    /// Mensaje listo para `400 validation_error`.
    pub fn validate(&self) -> Result<(), String> {
        self.student.validate()?;
        for guardian in &self.guardians {
            guardian.validate()?;
        }
        Ok(())
    }
}

/// Respuesta de `POST /api/v1/students/full`.
#[derive(Debug, Serialize)]
pub struct CreateStudentFullResponse {
    pub student: StudentResponse,
    pub guardians: Vec<StudentGuardianResponse>,
    pub enrollment: Option<EnrollmentResponse>,
}

/// Cuenta de acceso opcional dentro del alta completa de empleado.
/// La contraseña la genera el sistema y se entrega una sola vez.
#[derive(Debug, Deserialize)]
pub struct FullAccountInput {
    pub username: String,
    pub email: String,
}

impl FullAccountInput {
    /// Aplica las mismas reglas de alias y email que `/users`.
    ///
    /// # Errors
    ///
    /// Mensaje listo para `400 validation_error`.
    pub fn validate(&self) -> Result<(), String> {
        user_rules::validate_username_email(&self.username, &self.email)
    }
}

/// Payload de `POST /api/v1/employees/full`.
#[derive(Debug, Deserialize)]
pub struct CreateEmployeeFullRequest {
    pub employee: CreateEmployeeRequest,
    pub account: Option<FullAccountInput>,
}

impl CreateEmployeeFullRequest {
    /// Valida el empleado y, si viene, la cuenta.
    ///
    /// # Errors
    ///
    /// Mensaje listo para `400 validation_error`.
    pub fn validate(&self) -> Result<(), String> {
        self.employee.validate()?;
        // El alta de empleado exige cédula; reutilizar persona existente no
        // vuelve a enviarla (ya quedó validada al crear esa persona).
        if self.employee.person_id.is_none()
            && let Some(person) = self.employee.person.as_ref()
        {
            validate_required_document_pair(
                person.document_type.as_deref(),
                person.document_number.as_deref(),
            )?;
        }
        if let Some(account) = self.account.as_ref() {
            account.validate()?;
        }
        Ok(())
    }
}

/// Respuesta de `POST /api/v1/employees/full`.
#[derive(Debug, Serialize)]
pub struct CreateEmployeeFullResponse {
    pub employee: EmployeeResponse,
    pub user: Option<UserResponse>,
    /// Clave temporal, presente solo cuando se creó cuenta. Se muestra una
    /// única vez en el cliente y el usuario deberá cambiarla al entrar.
    pub temporary_password: Option<String>,
}

#[cfg(test)]
mod date_validation_tests {
    use super::*;

    #[test]
    fn birth_date_rules_match_adr_0024() {
        let today = Utc::now().date_naive();
        let future = today + chrono::Duration::days(1);
        assert!(validate_birth_date_not_future(Some(future)).is_err());

        let two_years_ago = today.with_year(today.year() - 2).expect("valid year");
        assert!(validate_student_birth_date(Some(two_years_ago)).is_ok());
        let toddler = today.with_year(today.year() - 1).expect("valid year");
        assert!(validate_student_birth_date(Some(toddler)).is_err());

        let hired = today.with_year(today.year() - 3).expect("valid year");
        let adult_birth = today.with_year(today.year() - 30).expect("valid year");
        assert!(validate_employee_birth_date(Some(adult_birth), Some(hired)).is_ok());
        let minor_birth = today.with_year(today.year() - 10).expect("valid year");
        assert!(validate_employee_birth_date(Some(minor_birth), Some(hired)).is_err());
    }

    #[test]
    fn phone_accepts_legacy_and_formats_without_storing_them() {
        for valid in [
            "0424-1234567",
            "0414-123.1234",
            "+58 414-123.1234",
            "04141231234",
        ] {
            assert!(validate_phone(Some(valid)).is_ok(), "{valid}");
        }
        assert!(validate_phone(Some("0414-abc1234")).is_err());
        assert!(validate_phone(Some("0414.123.1234+58")).is_err());
        assert!(validate_phone(Some("123")).is_err());
        assert!(validate_phone(None).is_ok());
    }

    #[test]
    fn future_admission_and_hire_dates_are_limited_to_one_year() {
        let today = Utc::now().date_naive();
        let too_far = today.with_year(today.year() + 3).expect("valid year");
        assert!(validate_date_not_too_far(Some(too_far), "hired_on").is_err());
        let soon = today.with_year(today.year() + 1).expect("valid year");
        assert!(validate_date_not_too_far(Some(soon), "admission_date").is_ok());
    }
}
