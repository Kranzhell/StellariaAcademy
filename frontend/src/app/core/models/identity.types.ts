
import { Role } from '@core/auth/permissions';

export interface PublicContext {
  initialized: boolean;
  smtp_configured: boolean;
  school_name: string | null;
  logo_etag: string | null;
  logo_url: string | null;
  setup_available: boolean;
}

export interface BootstrapRequest {
  username: string;
  email: string;
  password: string;
  first_names: string;
  last_names: string;
  document_type?: 'V' | 'E' | 'P';
  document_number?: string;
}

export interface BootstrapResponse {
  user_id: string;
  username: string;
  email: string;
  role: Role;
  employee_id: string | null;
}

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
  employee_id: string | null;
  role: Role;
  must_change_password?: boolean;
}

export interface ChangePasswordRequest {
  current_password: string;
  new_password: string;
}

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


export type UserStatus = 'active' | 'inactive' | 'blocked';

export interface UserResponse {
  user_id: string;
  username: string;
  email: string;
  status: UserStatus;
  employee_id: string | null;
  created_at: string;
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

export interface ListUsersParams {
  page?: number;
  page_size?: number;
  employee_id?: string;
  q?: string;
  status?: UserStatus;
}

export interface CreateUserRequest {
  employee_id: string;
  username: string;
  email: string;
}

export interface TemporaryPasswordResponse extends UserResponse {
  temporary_password: string;
}
