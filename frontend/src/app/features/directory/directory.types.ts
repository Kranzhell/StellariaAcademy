// =============================================================================
// Directory DTOs
// =============================================================================
// Espejo de `backend/src/modules/directory/dto.rs`. Mantener sincronizado
// cuando el backend anada o cambie campos.
//
// Nota: `PersonResponse.email` siempre llega `null` del backend
// (people.email es `citext` y la entidad lo marca `#[sea_orm(ignore)]`);
// se mantiene como `string | null` aqui para reflejar el contrato.
// =============================================================================

export interface Page<T> {
  items: T[];
  next_cursor: string | null;
}

export interface PersonInput {
  first_names: string;
  last_names: string;
  document_type?: string;
  document_number?: string;
  birth_date?: string;
  gender?: string;
  address?: string;
  phone?: string;
  email?: string;
}

export interface PersonResponse {
  id: string;
  first_names: string;
  last_names: string;
  document_type: string | null;
  document_number: string | null;
  birth_date: string | null;
  gender: string;
  address: string | null;
  phone: string | null;
  email: string | null;
}

export interface CreateEmployeeRequest {
  person_id?: string;
  person?: PersonInput;
  employee_code?: string;
  employee_type: string;
  position?: string;
  specialty?: string;
  hired_on?: string;
}

export interface EmployeeResponse {
  id: string;
  person_id: string;
  employee_code: string | null;
  employee_type: string;
  position: string | null;
  specialty: string | null;
  hired_on: string | null;
  ended_on: string | null;
  person: PersonResponse;
}

export interface CreateStudentRequest {
  person_id?: string;
  person?: PersonInput;
  student_code?: string;
  admission_date?: string;
}

export interface StudentResponse {
  id: string;
  person_id: string;
  student_code: string | null;
  admission_date: string | null;
  exit_date: string | null;
  person: PersonResponse;
}

export interface CreateGuardianRequest {
  person_id?: string;
  person?: PersonInput;
  occupation?: string;
}

export interface GuardianResponse {
  id: string;
  person_id: string;
  occupation: string | null;
  person: PersonResponse;
}

/// PATCH /api/v1/people/{id}. Todos los campos son opcionales; el
/// servicio del backend exige al menos uno. `email: ''` borra el email.
export interface UpdatePersonRequest {
  first_names?: string;
  last_names?: string;
  birth_date?: string;
  gender?: string;
  address?: string;
  phone?: string;
  email?: string;
}

/// PATCH /api/v1/employees/{id}. Todos opcionales; el servicio exige
/// al menos uno. `employee_code` se valida contra UNIQUE al persistir.
export interface UpdateEmployeeRequest {
  employee_code?: string;
  employee_type?: string;
  position?: string;
  specialty?: string;
  hired_on?: string;
  ended_on?: string;
}

/// PATCH /api/v1/students/{id}. Todos opcionales; el servicio exige al
/// menos uno. `student_code` se valida contra UNIQUE al persistir.
export interface UpdateStudentRequest {
  student_code?: string;
  admission_date?: string;
  exit_date?: string;
}

/// PATCH /api/v1/guardians/{id}. Todos opcionales; el servicio exige al
/// menos uno.
export interface UpdateGuardianRequest {
  occupation?: string;
}

export interface LinkGuardianRequest {
  guardian_id: string;
  relationship: string;
  is_primary?: boolean;
  can_pick_up?: boolean;
  receives_notifications?: boolean;
}

export interface StudentGuardianResponse {
  id: string;
  student_id: string;
  guardian_id: string;
  relationship: string;
  is_primary: boolean;
  can_pick_up: boolean;
  receives_notifications: boolean;
}

// =============================================================================
// Query params para los listados paginados (cursor-based, ver propuesta 0004)
// =============================================================================

export interface ListPeopleParams {
  cursor?: string;
  limit?: number;
}

export interface ListEmployeesParams {
  cursor?: string;
  limit?: number;
  employee_type?: string;
}

export interface ListStudentsParams {
  cursor?: string;
  limit?: number;
}

export interface ListGuardiansParams {
  cursor?: string;
  limit?: number;
}

export interface ListStudentGuardiansParams {
  cursor?: string;
  limit?: number;
}