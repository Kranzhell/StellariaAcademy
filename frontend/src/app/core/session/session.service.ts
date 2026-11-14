import { Service } from '@angular/core';
import { computed, signal } from '@angular/core';

import { Permission, Role, roleHasPermission } from '@core/auth/permissions';
import { LoginResponse } from '@features/identity/identity.types';

// =============================================================================
// SessionService
// =============================================================================
// Token y datos de sesion viven en memoria (signals). NO se persisten en
// localStorage ni sessionStorage: cerrar tab o recargar la pagina descarta
// la sesion, por decision documentada en
// `docs/architecture/TECHNICAL_DESIGN.md:222` y AGENTS.md ("token en
// memoria"). El backend sigue siendo la frontera de seguridad real; el
// frontend usa este servicio para que la UI reaccione a la sesion (nav
// filtrada por permisos, guard, etc.).
// =============================================================================

export interface SessionUser {
  readonly id: string;
  readonly employee_id: string | null;
  readonly username: string;
  readonly email: string;
  readonly role: Role;
}

@Service()
export class SessionService {
  private readonly _token = signal<string | null>(null);
  private readonly _user = signal<SessionUser | null>(null);
  private readonly _expiresAt = signal<Date | null>(null);

  readonly token = this._token.asReadonly();
  readonly user = this._user.asReadonly();
  readonly expiresAt = this._expiresAt.asReadonly();
  readonly isLoggedIn = computed(() => this._token() !== null && this._user() !== null);
  readonly role = computed<Role | null>(() => this._user()?.role ?? null);

  start(response: LoginResponse): void {
    this._token.set(response.token);
    this._user.set({
      id: response.user_id,
      employee_id: response.employee_id,
      username: response.username,
      email: response.email,
      role: response.role,
    });
    this._expiresAt.set(new Date(response.expires_at));
  }

  clear(): void {
    this._token.set(null);
    this._user.set(null);
    this._expiresAt.set(null);
  }

  hasPermission(permission: Permission): boolean {
    const r = this._user()?.role;
    return r !== undefined && roleHasPermission(r, permission);
  }

  hasAnyPermission(permissions: readonly Permission[]): boolean {
    return permissions.some((p) => this.hasPermission(p));
  }
}
