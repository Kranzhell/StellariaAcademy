import { inject } from '@angular/core';
import { CanActivateFn, Router } from '@angular/router';

import { Permission } from '@core/auth/permissions';
import { SessionService } from '@core/session/session.service';
import { ToastService } from '@shared/toast/toast.service';


export function permissionGuard(required: readonly Permission[]): CanActivateFn {
  return () => {
    const session = inject(SessionService);
    const router = inject(Router);
    const toast = inject(ToastService);

    if (session.hasAnyPermission(required)) {
      return true;
    }

    toast.info('No tienes permisos para acceder a esta sección.');
    return router.parseUrl('/dashboard');
  };
}
