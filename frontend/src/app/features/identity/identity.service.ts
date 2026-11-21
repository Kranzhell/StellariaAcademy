import { HttpClient } from '@angular/common/http';
import { Service, inject } from '@angular/core';
import { Observable } from 'rxjs';

import {
  BootstrapRequest,
  BootstrapResponse,
  CreateUserRequest,
  ForgotRequest,
  LoginRequest,
  LoginResponse,
  PublicContext,
  ResetRequest,
  ResetUserPasswordRequest,
  UserPage,
  UserResponse,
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

  /** Contexto público (sin JWT): estado del alta inicial, SMTP e identidad. */
  publicContext(): Observable<PublicContext> {
    return this.http.get<PublicContext>('/auth/public-context');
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

  // ── Administración de cuentas (Director / Coordinador) ────────────────

  listUsers(employeeId: string): Observable<UserPage> {
    return this.http.get<UserPage>('/users', {
      params: { employee_id: employeeId },
    });
  }

  createUser(request: CreateUserRequest): Observable<UserResponse> {
    return this.http.post<UserResponse>('/users', request);
  }

  resetUserPassword(
    userId: string,
    request: ResetUserPasswordRequest,
  ): Observable<UserResponse> {
    return this.http.post<UserResponse>(`/users/${userId}/reset-password`, request);
  }
}
