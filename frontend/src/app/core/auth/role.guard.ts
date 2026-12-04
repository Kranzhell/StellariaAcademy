import { inject } from '@angular/core';
import { CanActivateFn, Router } from '@angular/router';

import { Role } from '@core/auth/permissions';
import { SessionService } from '@core/session/session.service';
import { ToastService } from '@shared/toast/toast.service';


export function roleGuard(
  allowed: readonly Role[],
  redirectTo = '/grading/gradebook',
  deniedMessage = 'Esa vista es administrativa. Te llevamos a tu Planilla de Notas.',
): CanActivateFn {
  return () => {
    const session = inject(SessionService);
    const router = inject(Router);
    const toast = inject(ToastService);
    const role = session.role();

    if (role !== null && allowed.includes(role)) {
      return true;
    }

    toast.info(deniedMessage);
    return router.parseUrl(redirectTo);
  };
}
