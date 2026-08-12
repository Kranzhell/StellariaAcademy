// =============================================================================
// Identity DTOs
// =============================================================================
// Espejo de `backend/src/modules/identity/dto.rs`. Mantener sincronizado
// cuando el backend anada o cambie campos.
// =============================================================================

import { Role } from '@core/auth/permissions';

export interface BootstrapRequest {
  first_names: string;
  last_names: string;
  document_type?: string;
  document_number?: string;
  gender?: string;
  phone?: string;
  address?: string;
  email: string;
  password: string;
  position?: string;
}

export interface BootstrapResponse {
  user_id: string;
  employee_id: string;
  person_id: string;
  email: string;
}

export interface LoginRequest {
  email: string;
  password: string;
}

export interface LoginResponse {
  token: string;
  expires_at: string;
  user_id: string;
  /// `employee_id` asociado al usuario. `null` cuando el usuario no está
  /// vinculado a un empleado. El frontend lo usa para filtrar alcances
  /// homeroom en `enrollment` cuando el rol es `Teacher`.
  employee_id: string | null;
  email: string;
  role: Role;
}
