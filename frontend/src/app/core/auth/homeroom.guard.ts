import { inject } from '@angular/core';
import { CanActivateFn, Router } from '@angular/router';
import { Observable, catchError, firstValueFrom, map, of } from 'rxjs';

import { Role } from '@core/auth/permissions';
import { SessionService } from '@core/session/session.service';
import { GradingScopeService } from '@features/grading/grading-scope.service';
import { MyScopeResponse } from '@features/grading/grading.types';
import { ToastService } from '@shared/toast/toast.service';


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
