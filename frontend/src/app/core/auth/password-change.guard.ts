import { inject } from '@angular/core';
import { CanActivateFn, Router } from '@angular/router';

import { SessionService } from '@core/session/session.service';

// =============================================================================
// Guards del cambio obligatorio de contraseña
// =============================================================================
// La bandera vive en la BD y se refleja en la sesión persistida. Estos guards
// solo ordenan la navegación: la frontera de seguridad real es el 403
// `password_change_required` del backend (ver error.interceptor.ts).
// =============================================================================

/** Cualquier ruta del shell redirige al flujo cuando el cambio está pendiente. */
export const passwordChangeRequiredGuard: CanActivateFn = () => {
  const session = inject(SessionService);
  const router = inject(Router);

  if (session.isLoggedIn() && session.mustChangePassword()) {
    return router.parseUrl('/identity/change-password');
  }
  return true;
};

/** La pantalla de cambio solo tiene sentido con la sesión recién iniciada. */
export const passwordChangeScreenGuard: CanActivateFn = () => {
  const session = inject(SessionService);
  const router = inject(Router);

  if (!session.isLoggedIn()) {
    return router.parseUrl('/identity/login');
  }
  if (!session.mustChangePassword()) {
    return router.parseUrl('/dashboard');
  }
  return true;
};
