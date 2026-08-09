use chrono::NaiveDate;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::core::pagination::PaginationParams;

// ── Personas ──────────────────────────────────────────────────────────

/// Datos de persona para crear o actualizar. `email` es `citext` en PostgreSQL
/// y se maneja con SQL parametrizado, no mediante `ActiveModel`.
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

/// Query string para `GET /api/v1/people`. Embebe [`PaginationParams`]
/// (`cursor`, `limit`) y queda lista para filtros adicionales en
/// iteraciones futuras.
#[derive(Debug, Default, Deserialize)]
pub struct ListPeopleQuery {
    #[serde(flatten)]
    pub pagination: PaginationParams,
}

/// PATCH /api/v1/people/{id}. Todos los campos son opcionales; el
/// servicio exige al menos uno. La edición de `document_type` /
/// `document_number` se difiere a una iteración corta aparte por la
/// complejidad de UX ante UNIQUE constraints.
#[derive(Debug, Default, Deserialize)]
pub struct UpdatePersonRequest {
    pub first_names: Option<String>,
    pub last_names: Option<String>,
    pub birth_date: Option<NaiveDate>,
    pub gender: Option<String>,
    pub address: Option<String>,
    pub phone: Option<String>,
    /// `Some("")` borra el email; `None` lo deja intacto.
    pub email: Option<String>,
}

// ── Empleados ─────────────────────────────────────────────────────────

/// Crear empleado. Puede reutilizar una persona existente con `person_id`
/// o crear una nueva con `person`.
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

/// PATCH /api/v1/employees/{id}. Todos opcionales; el servicio exige al
/// menos uno. `employee_code` se valida contra UNIQUE al persistir.
#[derive(Debug, Default, Deserialize)]
pub struct UpdateEmployeeRequest {
    pub employee_code: Option<String>,
    pub employee_type: Option<String>,
    pub position: Option<String>,
    pub specialty: Option<String>,
    pub hired_on: Option<NaiveDate>,
    pub ended_on: Option<NaiveDate>,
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
}

/// Query string para `GET /api/v1/employees`. Acepta el filtro
/// opcional `employee_type` y embebe [`PaginationParams`].
#[derive(Debug, Default, Deserialize)]
pub struct ListEmployeesQuery {
    pub employee_type: Option<String>,
    #[serde(flatten)]
    pub pagination: PaginationParams,
}

// ── Estudiantes ───────────────────────────────────────────────────────

/// Crear estudiante. Puede reutilizar una persona existente o crear una nueva.
#[derive(Debug, Deserialize)]
pub struct CreateStudentRequest {
    pub person_id: Option<Uuid>,
    pub person: Option<PersonInput>,
    pub student_code: Option<String>,
    pub admission_date: Option<NaiveDate>,
}

/// PATCH /api/v1/students/{id}. Todos opcionales; el servicio exige al
/// menos uno.
#[derive(Debug, Default, Deserialize)]
pub struct UpdateStudentRequest {
    pub student_code: Option<String>,
    pub admission_date: Option<NaiveDate>,
    pub exit_date: Option<NaiveDate>,
}

#[derive(Debug, Serialize)]
pub struct StudentResponse {
    pub id: Uuid,
    pub person_id: Uuid,
    pub student_code: Option<String>,
    pub admission_date: Option<NaiveDate>,
    pub exit_date: Option<NaiveDate>,
    pub person: PersonResponse,
}

/// Query string para `GET /api/v1/students`. Embebe [`PaginationParams`].
#[derive(Debug, Default, Deserialize)]
pub struct ListStudentsQuery {
    #[serde(flatten)]
    pub pagination: PaginationParams,
}

// ── Representantes ────────────────────────────────────────────────────

/// Crear representante. Puede reutilizar una persona existente o crear una nueva.
#[derive(Debug, Deserialize)]
pub struct CreateGuardianRequest {
    pub person_id: Option<Uuid>,
    pub person: Option<PersonInput>,
    pub occupation: Option<String>,
}

/// PATCH /api/v1/guardians/{id}. Todos opcionales; el servicio exige al
/// menos uno.
#[derive(Debug, Default, Deserialize)]
pub struct UpdateGuardianRequest {
    pub occupation: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct GuardianResponse {
    pub id: Uuid,
    pub person_id: Uuid,
    pub occupation: Option<String>,
    pub person: PersonResponse,
}

/// Query string para `GET /api/v1/guardians`. Embebe [`PaginationParams`].
#[derive(Debug, Default, Deserialize)]
pub struct ListGuardiansQuery {
    #[serde(flatten)]
    pub pagination: PaginationParams,
}

// ── Relación estudiante-representante ─────────────────────────────────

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

/// Query string para `GET /api/v1/students/{id}/guardians`. Embebe
/// [`PaginationParams`].
#[derive(Debug, Default, Deserialize)]
pub struct ListStudentGuardiansQuery {
    #[serde(flatten)]
    pub pagination: PaginationParams,
}
