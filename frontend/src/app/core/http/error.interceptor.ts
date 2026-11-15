import { HttpErrorResponse, HttpInterceptorFn } from '@angular/common/http';
import { inject } from '@angular/core';
import { Router } from '@angular/router';
import { catchError, throwError } from 'rxjs';

import { AppError } from '@core/errors/app-error';
import { SessionService } from '@core/session/session.service';
import { PendingRedirectService } from '@core/auth/pending-redirect.service';

// =============================================================================
// errorInterceptor
// =============================================================================
// Mapea el body de error del backend Loco ({ error, description }) a un
// AppError estable. En 401 limpia la sesion y redirige a /identity/login, salvo
// en los propios endpoints de auth (login, bootstrap) donde un 401 indica
// credenciales invalidas y debe llegar al componente como cualquier otro error.
// =============================================================================

const AUTH_BYPASS_PATHS = ['/auth/login', '/auth/bootstrap'];

export const errorInterceptor: HttpInterceptorFn = (req, next) => {
  const session = inject(SessionService);
  const router = inject(Router);
  const pendingRedirect = inject(PendingRedirectService);

  return next(req).pipe(
    catchError((err: HttpErrorResponse) => {
      if (err.status === 401 && !AUTH_BYPASS_PATHS.some((p) => req.url.includes(p))) {
        session.clear();
        pendingRedirect.remember(router.url);
        void router.navigate(['/identity/login']);
      }

      const body = err.error as
        | (Partial<AppError> & { description?: string })
        | undefined;
      const appError: AppError = {
        error: body?.error ?? 'unknown_error',
        message: body?.description ?? body?.message ?? err.message,
      };
      return throwError(() => ({ status: err.status, ...appError }));
    }),
  );
};
