import { HttpClient } from '@angular/common/http';
import { Service, inject } from '@angular/core';
import { Observable } from 'rxjs';

import {
  BootstrapRequest,
  BootstrapResponse,
  ForgotRequest,
  LoginRequest,
  LoginResponse,
  ResetRequest,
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
}
