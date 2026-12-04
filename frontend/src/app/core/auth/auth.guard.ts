import { inject } from '@angular/core';
import { CanActivateFn, Router } from '@angular/router';

import { SessionService } from '@core/session/session.service';
import { PendingRedirectService } from './pending-redirect.service';


export const authGuard: CanActivateFn = (_route, state) => {
  const session = inject(SessionService);
  const router = inject(Router);
  const pendingRedirect = inject(PendingRedirectService);

  if (session.isLoggedIn()) {
    return true;
  }

  pendingRedirect.remember(state.url);
  return router.parseUrl('/identity/login');
};
