import { inject } from '@angular/core';
import { CanActivateFn, Router } from '@angular/router';

import { SessionService } from '@core/session/session.service';

// =============================================================================
// authGuard
// =============================================================================
// Bloquea el acceso a rutas autenticadas cuando no hay sesion. NO es
// frontera de seguridad: el backend revalida cada request con JWT y los
// permisos por RBAC. Este guard solo evita que la UI pinte paginas a las
// que el usuario no puede entrar.
// =============================================================================

export const authGuard: CanActivateFn = (_route, state) => {
  const session = inject(SessionService);
  const router = inject(Router);

  if (session.isLoggedIn()) {
    return true;
  }

  return router.createUrlTree(['/identity/login'], {
    queryParams: { returnUrl: state.url },
  });
};
