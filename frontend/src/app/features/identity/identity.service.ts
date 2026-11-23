import { HttpClient, HttpParams } from '@angular/common/http';
import { Service, inject } from '@angular/core';
import { Observable, map } from 'rxjs';

import {
  BootstrapRequest,
  BootstrapResponse,
  ChangePasswordRequest,
  CreateUserRequest,
  CurrentUserProfile,
  ForgotRequest,
  ListUsersParams,
  LoginRequest,
  LoginResponse,
  PublicContext,
  ResetRequest,
  TemporaryPasswordResponse,
  UserPage,
} from './identity.types';

// =============================================================================
// IdentityService
// =============================================================================
// Cliente HTTP del feature identity. Mantiene una sola responsabilidad:
// serializar requests contra /auth/* y devolver Observables tipados. NO
// guarda estado de sesion; eso es trabajo de SessionService. Tras un
// login exitoso, el componente llama session.start(response) por su
// cuenta para mantener el acoplamiento explicito.
// =============================================================================

@Service()
export class IdentityService {
  private readonly http = inject(HttpClient);

  /** Contexto público (sin JWT): estado del alta inicial, SMTP e identidad.
   * Acepta tanto `snake_case` (contrato Rust) como `camelCase` por si un
   * proxy intermedia transforma las claves. */
  publicContext(): Observable<PublicContext> {
    type Raw = Partial<PublicContext> & {
      smtpConfigured?: boolean;
      schoolName?: string | null;
      logoEtag?: string | null;
      logoUrl?: string | null;
      setupAvailable?: boolean;
    };
    return this.http.get<Raw>('/auth/public-context').pipe(
      map((raw): PublicContext => ({
        initialized: raw.initialized ?? false,
        smtp_configured: raw.smtp_configured ?? raw.smtpConfigured ?? false,
        school_name: raw.school_name ?? raw.schoolName ?? null,
        logo_etag: raw.logo_etag ?? raw.logoEtag ?? null,
        logo_url: raw.logo_url ?? raw.logoUrl ?? null,
        setup_available: raw.setup_available ?? raw.setupAvailable ?? false,
      })),
    );
  }

  bootstrap(request: BootstrapRequest): Observable<BootstrapResponse> {
    return this.http.post<BootstrapResponse>('/auth/bootstrap', request);
  }

  login(request: LoginRequest): Observable<LoginResponse> {
    return this.http.post<LoginResponse>('/auth/login', request);
  }

  forgot(request: ForgotRequest): Observable<void> {
    return this.http.post<void>('/auth/forgot', request);
  }

  reset(request: ResetRequest): Observable<void> {
    return this.http.post<void>('/auth/reset', request);
  }

  /** `GET /auth/current` — perfil completo del usuario autenticado. */
  current(): Observable<CurrentUserProfile> {
    return this.http.get<CurrentUserProfile>('/auth/current');
  }

  /**
   * `POST /auth/change-password` — el JWT permanece vigente (sin logout).
   * Errores esperados: `invalid_current_password`, `password_not_changed` y
   * `validation_error` (todos 400; ver componente para los textos de usuario).
   */
  changePassword(request: ChangePasswordRequest): Observable<void> {
    return this.http.post<void>('/auth/change-password', request);
  }

  // ── Administración de cuentas (Director / Coordinador) ────────────────

  /** `GET /users`: búsqueda, filtro de estado y paginación resueltos en servidor. */
  listUsers(params?: ListUsersParams): Observable<UserPage> {
    return this.http.get<UserPage>('/users', {
      params: this.buildParams(params),
    });
  }

  createUser(request: CreateUserRequest): Observable<TemporaryPasswordResponse> {
    return this.http.post<TemporaryPasswordResponse>('/users', request);
  }

  /** El backend genera la clave: no se envía ningún body. */
  resetUserPassword(userId: string): Observable<TemporaryPasswordResponse> {
    return this.http.post<TemporaryPasswordResponse>(`/users/${userId}/reset-password`, null);
  }

  /** Params tipados: omite vacíos para no enviar `?status=` al backend. */
  private buildParams(params?: ListUsersParams): HttpParams {
    let httpParams = new HttpParams();
    if (!params) {
      return httpParams;
    }
    for (const [key, value] of Object.entries(params)) {
      if (value === undefined || value === null || value === '') {
        continue;
      }
      httpParams = httpParams.set(key, String(value));
    }
    return httpParams;
  }
}
