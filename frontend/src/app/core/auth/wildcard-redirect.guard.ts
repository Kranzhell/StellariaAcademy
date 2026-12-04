import { inject } from '@angular/core';
import { CanActivateFn, Router } from '@angular/router';

import { SessionService } from '@core/session/session.service';


export const wildcardRedirectGuard: CanActivateFn = (_route, _state) => {
  const session = inject(SessionService);
  const router = inject(Router);

  return router.parseUrl(session.isLoggedIn() ? '/dashboard' : '/identity/login');
};