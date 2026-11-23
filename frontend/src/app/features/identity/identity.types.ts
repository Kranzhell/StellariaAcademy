// =============================================================================
// Identity DTOs
// =============================================================================
// Espejo de `backend/src/controllers/auth.rs` y `views/auth.rs`.
// Mantener sincronizado cuando el backend cambie el contrato.
// =============================================================================

import { Role } from '@core/auth/permissions';

/** `GET /auth/public-context` — datos públicos para la pantalla de acceso. */
export interface PublicContext {
  initialized: boolean;
  smtp_configured: boolean;
  school_name: string | null;
  logo_etag: string | null;
  logo_url: string | null;
  setup_available: boolean;
}

/** Cuerpo de `POST /auth/bootstrap` (solo el primer usuario del sistema). */
export interface BootstrapRequest {
  username: string;
  email: string;
  password: string;
  first_names: string;
  last_names: string;
  document_type?: 'V' | 'E' | 'P';
  document_number?: string;
}

/** Respuesta 201 del bootstrap. No incluye token: se inicia sesión después. */
export interface BootstrapResponse {
  user_id: string;
  username: string;
  email: string;
  role: Role;
  employee_id: string | null;
}

/** `identifier` acepta el email o el alias de acceso (`username`). */
export interface LoginRequest {
  identifier: string;
  password: string;
}

export interface LoginResponse {
  token: string;
  expires_at: string;
  user_id: string;
  username: string;
  email: string;
  /// `employee_id` asociado al usuario. El bootstrap del Director ya lo crea
  /// vinculado; se conserva nullable por el contrato del JWT.
  employee_id: string | null;
  role: Role;
  /** La API permanece bloqueada hasta completar el cambio de contraseña.
   * El backend siempre lo envía; opcional en TS para no romper fixtures. */
  must_change_password?: boolean;
}

/** `POST /auth/change-password` — el JWT sigue vigente tras el cambio. */
export interface ChangePasswordRequest {
  current_password: string;
  new_password: string;
}

/**
 * `GET /auth/current` — identidad completa del usuario autenticado.
 * Los campos de persona/empleado son aditivos y nullable: no aplican a todos
 * los usuarios (p. ej. un director sin especialidad o sin empleado vinculado).
 */
export interface CurrentUserProfile {
  user_id: string;
  username: string;
  email: string;
  role: Role;
  employee_id: string | null;
  first_names?: string | null;
  last_names?: string | null;
  document_type?: string | null;
  document_number?: string | null;
  position?: string | null;
  specialty?: string | null;
  employee_type?: string | null;
  must_change_password?: boolean;
}

export interface ForgotRequest {
  email: string;
}

export interface ResetRequest {
  token: string;
  password: string;
}

// =============================================================================
// Administración de cuentas (`/api/v1/users`, solo Director/Coordinador)
// =============================================================================

export type UserStatus = 'active' | 'inactive' | 'blocked';

export interface UserResponse {
  user_id: string;
  username: string;
  email: string;
  status: UserStatus;
  employee_id: string | null;
  created_at: string;
  /**
   * Aditivos del listado (Bloque 8). El backend siempre los envía; se marcan
   * como opcionales en TS para no romper los fixtures existentes de la ficha
   * del empleado, que construyen `UserResponse` con el contrato anterior.
   * `role` usa los valores estables de `Role` (director, coordinator, teacher,
   * administrative) o `null` si la cuenta no está vinculada a un empleado.
   */
  employee_name?: string | null;
  role?: string | null;
  must_change_password?: boolean;
}

export interface UserPage {
  items: UserResponse[];
  page: number;
  page_size: number;
  total_pages: number;
  total_items: number;
}

/** Parámetros del `GET /users` (búsqueda y filtros resueltos en servidor). */
export interface ListUsersParams {
  page?: number;
  page_size?: number;
  employee_id?: string;
  q?: string;
  status?: UserStatus;
}

/** POST /users: habilita el acceso de un empleado existente. */
export interface CreateUserRequest {
  employee_id: string;
  username: string;
  email: string;
}

/**
 * Alta y reset incluyen la clave temporal generada por el backend. Aparece
 * solo en esa respuesta: nunca en `GET /users`, ni en el detalle, ni en logs.
 */
export interface TemporaryPasswordResponse extends UserResponse {
  temporary_password: string;
}
