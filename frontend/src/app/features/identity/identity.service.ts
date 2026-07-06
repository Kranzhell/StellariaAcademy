import { HttpClient, HttpHeaders } from '@angular/common/http';
import { Service, inject } from '@angular/core';
import { Observable } from 'rxjs';

import { BootstrapRequest, BootstrapResponse, LoginRequest, LoginResponse } from './identity.types';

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

  bootstrap(request: BootstrapRequest, token?: string): Observable<BootstrapResponse> {
    const headers = token ? new HttpHeaders({ 'X-Bootstrap-Token': token }) : undefined;
    return this.http.post<BootstrapResponse>('/auth/bootstrap', request, { headers });
  }

  login(request: LoginRequest): Observable<LoginResponse> {
    return this.http.post<LoginResponse>('/auth/login', request);
  }
}
