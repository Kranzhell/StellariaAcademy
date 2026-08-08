import { inject } from '@angular/core';
import { CanActivateFn, Router } from '@angular/router';

import { SessionService } from '@core/session/session.service';

// =============================================================================
// wildcardRedirectGuard
// =============================================================================
// Resuelve cualquier ruta desconocida ('**') a un destino sensato segun
// el estado de sesion: si el usuario esta autenticado, lo manda al
// panel; si no, al login. Asi evitamos que un usuario logueado que
// escriba una URL mal termine en el flujo de login (donde el guard de
// 'if logged in' lo redirige otra vez al panel, generando un bucle).
// =============================================================================

export const wildcardRedirectGuard: CanActivateFn = (_route, _state) => {
  const session = inject(SessionService);
  const router = inject(Router);

  return router.parseUrl(session.isLoggedIn() ? '/dashboard' : '/identity/login');
};