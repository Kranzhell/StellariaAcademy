import { Service } from '@angular/core';
import { computed, signal } from '@angular/core';

import { Permission, Role, roleHasPermission } from '@core/auth/permissions';
import { LoginResponse } from '@features/identity/identity.types';

// =============================================================================
// SessionService
// =============================================================================
// Token y datos de sesion viven en signals y se persisten en `sessionStorage`
// (clave `stellaria.session.v1`) para que recargar la pagina (F5) no expulse
// al usuario. sessionStorage muere al cerrar la pestana, a diferencia de
// localStorage, que sobreviviria entre sesiones de navegacion.
//
// Al hidratar se descarta cualquier sesion ya expirada. El token sigue siendo
// legible por scripts (XSS), pero la frontera de seguridad real es el backend:
// cada request se revalida con el JWT y el RBAC del servidor.
// =============================================================================

const STORAGE_KEY = 'stellaria.session.v1';

interface PersistedSession {
  readonly token: string;
  readonly user: SessionUser;
  /** ISO 8601. */
  readonly expiresAt: string;
  /** El backend exige cambiar la contraseña antes de usar la API. */
  readonly mustChangePassword?: boolean;
}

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
  private readonly _mustChangePassword = signal(false);

  readonly token = this._token.asReadonly();
  readonly user = this._user.asReadonly();
  readonly expiresAt = this._expiresAt.asReadonly();
  readonly mustChangePassword = this._mustChangePassword.asReadonly();
  readonly isLoggedIn = computed(() => this._token() !== null && this._user() !== null);
  readonly role = computed<Role | null>(() => this._user()?.role ?? null);

  constructor() {
    this.hydrate();
  }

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
    this._mustChangePassword.set(response.must_change_password === true);
    this.persist();
  }

  /** El interceptor lo activa si otra pestaña recibe un reset administrativo. */
  markMustChangePassword(): void {
    if (!this.isLoggedIn()) return;
    this._mustChangePassword.set(true);
    this.persist();
  }

  /** Tras cambiar la clave la sesión queda habilitada sin nuevo login. */
  clearMustChangePassword(): void {
    this._mustChangePassword.set(false);
    this.persist();
  }

  clear(): void {
    this._token.set(null);
    this._user.set(null);
    this._expiresAt.set(null);
    this._mustChangePassword.set(false);
    this.removePersisted();
  }

  hasPermission(permission: Permission): boolean {
    const r = this._user()?.role;
    return r !== undefined && roleHasPermission(r, permission);
  }

  /** Alias legible para templates/componentes: `session.can(Permission.X)`. */
  can(permission: Permission): boolean {
    return this.hasPermission(permission);
  }

  hasAnyPermission(permissions: readonly Permission[]): boolean {
    return permissions.some((p) => this.hasPermission(p));
  }

  private hydrate(): void {
    const raw = this.storage?.getItem(STORAGE_KEY);
    if (!raw) {
      return;
    }
    try {
      const parsed = JSON.parse(raw) as Partial<PersistedSession>;
      const expiresAt = parsed.expiresAt ? new Date(parsed.expiresAt) : null;
      const valid =
        typeof parsed.token === 'string' &&
        parsed.token.length > 0 &&
        parsed.user !== undefined &&
        expiresAt !== null &&
        !Number.isNaN(expiresAt.getTime()) &&
        expiresAt.getTime() > Date.now();
      if (!valid) {
        this.removePersisted();
        return;
      }
      this._token.set(parsed.token as string);
      this._user.set(parsed.user as SessionUser);
      this._expiresAt.set(expiresAt as Date);
      this._mustChangePassword.set(parsed.mustChangePassword === true);
    } catch {
      this.removePersisted();
    }
  }

  private persist(): void {
    const token = this._token();
    const user = this._user();
    const expiresAt = this._expiresAt();
    if (!token || !user || !expiresAt) {
      return;
    }
    const payload: PersistedSession = {
      token,
      user,
      expiresAt: expiresAt.toISOString(),
      mustChangePassword: this._mustChangePassword(),
    };
    this.storage?.setItem(STORAGE_KEY, JSON.stringify(payload));
  }

  private removePersisted(): void {
    this.storage?.removeItem(STORAGE_KEY);
  }

  private get storage(): Storage | null {
    return typeof sessionStorage === 'undefined' ? null : sessionStorage;
  }
}
