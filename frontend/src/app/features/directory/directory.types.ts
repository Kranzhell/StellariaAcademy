// =============================================================================
// Directory DTOs
// =============================================================================
// Espejo de `backend/src/views/directory.rs`. Contrato HTTP nuevo:
//   * Paginación Loco: `page` / `page_size` con metadata aplanada.
//   * Enums estables de la base (`V`, `E`, `P`, `teacher`, `mother`, …).
//   * Personas con documento normalizado en el backend (V/E solo dígitos,
//     P mayúsculas); el cliente no normaliza.
//   * Soft-delete vía DELETE; los listados excluyen borrados.
// =============================================================================

export interface Page<T> {
  items: T[];
  page: number;
  page_size: number;
  total_pages: number;
  total_items: number;
}

export type DocumentType = 'V' | 'E' | 'P';
export type GenderType = 'male' | 'female' | 'other' | 'unspecified';
export type EmployeeType = 'director' | 'coordinator' | 'teacher' | 'administrative';
export type GuardianRelationship =
  | 'mother'
  | 'father'
  | 'grandparent'
  | 'sibling'
  | 'tutor'
  | 'other';

export interface PersonInput {
  first_names: string;
  last_names: string;
  document_type?: DocumentType;
  document_number?: string;
  birth_date?: string;
  gender?: GenderType;
  address?: string;
  phone?: string;
  email?: string;
}

export interface PersonResponse {
  id: string;
  first_names: string;
  last_names: string;
  document_type: DocumentType | null;
  document_number: string | null;
  birth_date: string | null;
  gender: GenderType;
  address: string | null;
  phone: string | null;
  email: string | null;
}

export interface CreateEmployeeRequest {
  person_id?: string;
  person?: PersonInput;
  employee_code?: string;
  employee_type: EmployeeType;
  position?: string;
  specialty?: string;
  hired_on?: string;
}

export interface EmployeeResponse {
  id: string;
  person_id: string;
  employee_code: string | null;
  employee_type: EmployeeType;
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

/// PATCH /api/v1/people/{id}. Todos los campos son opcionales; el servicio
/// del backend exige al menos uno. `email: ''` borra el email y `birth_date:
/// null` limpia la fecha (omitirla la conserva).
export interface UpdatePersonRequest {
  first_names?: string;
  last_names?: string;
  birth_date?: string | null;
  gender?: GenderType;
  address?: string;
  phone?: string;
  email?: string;
}

/// PATCH /api/v1/employees/{id}. Todos opcionales; el servicio exige al
/// menos uno. Cadena vacía limpia `employee_code`/`position`/`specialty`.
export interface UpdateEmployeeRequest {
  employee_code?: string;
  employee_type?: EmployeeType;
  position?: string;
  specialty?: string;
  hired_on?: string;
  /** `null` limpia la fecha de egreso; omitirla la conserva. */
  ended_on?: string | null;
}

/// PATCH /api/v1/students/{id}. Todos opcionales; el servicio exige al
/// menos uno.
export interface UpdateStudentRequest {
  student_code?: string;
  /** `null` limpia la fecha; omitirla la conserva. */
  admission_date?: string | null;
  exit_date?: string | null;
}

/// PATCH /api/v1/guardians/{id}. Todos opcionales; el servicio exige al
/// menos uno.
export interface UpdateGuardianRequest {
  occupation?: string;
}

export interface LinkGuardianRequest {
  guardian_id: string;
  relationship: GuardianRelationship;
  is_primary?: boolean;
  can_pick_up?: boolean;
  receives_notifications?: boolean;
}

export interface EmployeeProfileRef {
  id: string;
  employee_code: string | null;
  employee_type: EmployeeType;
  position: string | null;
}

export interface StudentProfileRef {
  id: string;
  student_code: string | null;
}

export interface GuardianProfileRef {
  id: string;
  occupation: string | null;
}

/** Respuesta de GET /people/{id}/profiles: perfiles activos de la persona. */
export interface PersonProfilesResponse {
  employee: EmployeeProfileRef | null;
  student: StudentProfileRef | null;
  guardian: GuardianProfileRef | null;
}

export interface StudentGuardianResponse {
  id: string;
  student_id: string;
  guardian_id: string;
  relationship: GuardianRelationship;
  is_primary: boolean;
  can_pick_up: boolean;
  receives_notifications: boolean;
}

// =============================================================================
// Query params de los listados paginados (page/page_size de Loco)
// =============================================================================

export interface ListPeopleParams {
  page?: number;
  page_size?: number;
}

export interface ListEmployeesParams {
  page?: number;
  page_size?: number;
  employee_type?: EmployeeType;
}

export interface ListStudentsParams {
  page?: number;
  page_size?: number;
}

export interface ListGuardiansParams {
  page?: number;
  page_size?: number;
}

export interface ListStudentGuardiansParams {
  page?: number;
  page_size?: number;
}
