import { inject } from '@angular/core';
import { CanActivateFn, Router } from '@angular/router';
import { Observable, catchError, firstValueFrom, map, of } from 'rxjs';

import { Role } from '@core/auth/permissions';
import { SessionService } from '@core/session/session.service';
import { GradingScopeService } from '@features/grading/grading-scope.service';
import { MyScopeResponse } from '@features/grading/grading.types';
import { ToastService } from '@shared/toast/toast.service';

// =============================================================================
// homeroomGuard
// =============================================================================
// Bloquea vistas exclusivas del Docente Guía (Mi Curso, boletines integrales).
// No es frontera de seguridad: el backend revalida el cargo de guía del año
// activo en cada endpoint. Evita que un especialista o auxiliar entre por URL.
//
// Un fallo de red (status === 0 / timeout en LAN) NO debe abortar el router:
// el `catchError` distingue «sin alcance» de «scope no disponible» y manda a
// /dashboard con un toast de conexión en el segundo caso.
// =============================================================================

interface ScopeCheck {
  readonly reachable: boolean;
  readonly isHomeroom: boolean;
}

export function homeroomGuard(): CanActivateFn {
  return () => {
    const session = inject(SessionService);
    if (session.role() !== Role.Teacher) {
      return true;
    }

    const router = inject(Router);
    const toast = inject(ToastService);

    // `myScope$` es el observable interno del GradingScopeService (ya incluye
    // el tick de sesión y el shareReplay). Se lee sin publicarlo ni volver a
    // suscribir la petición: el servicio sigue siendo el dueño de la caché.
    const scope = inject(GradingScopeService) as unknown as {
      readonly myScope$: Observable<MyScopeResponse>;
    };

    return firstValueFrom(
      scope.myScope$.pipe(
        map((s): ScopeCheck => ({ reachable: true, isHomeroom: s.is_homeroom === true })),
        catchError(() => of<ScopeCheck>({ reachable: false, isHomeroom: false })),
      ),
    ).then(({ reachable, isHomeroom }) => {
      if (reachable && isHomeroom) {
        return true;
      }
      if (!reachable) {
        toast.info('No se pudo verificar tu alcance. Revisa la conexión con el servidor.');
        return router.parseUrl('/dashboard');
      }
      toast.info('Solo el Docente Guía puede ver esta vista. Te llevamos a tu Planilla de Notas.');
      return router.parseUrl('/grading/gradebook');
    });
  };
}
