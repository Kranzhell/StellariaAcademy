import { inject } from '@angular/core';
import { CanActivateFn, Router } from '@angular/router';

import { SessionService } from '@core/session/session.service';


export const passwordChangeRequiredGuard: CanActivateFn = () => {
  const session = inject(SessionService);
  const router = inject(Router);

  if (session.isLoggedIn() && session.mustChangePassword()) {
    return router.parseUrl('/identity/change-password');
  }
  return true;
};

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
