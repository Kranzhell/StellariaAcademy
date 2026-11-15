import { inject } from '@angular/core';
import { CanActivateFn, Router } from '@angular/router';

import { Permission } from '@core/auth/permissions';
import { SessionService } from '@core/session/session.service';
import { ToastService } from '@shared/toast/toast.service';

// =============================================================================
// permissionGuard
// =============================================================================
// Evita que un usuario entre por URL a una sección para la que no tiene el
// permiso de lectura requerido (p. ej. un Docente en /directory/employees).
// NO es frontera de seguridad: el backend revalida cada request y responde
// 403. Aquí solo se pre-redirige al panel y se explica el motivo con un toast.
//
// Uso: `canActivate: [permissionGuard([Permission.EmployeeRead])]`.
// =============================================================================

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
