import { HttpErrorResponse, HttpInterceptorFn } from '@angular/common/http';
import { inject } from '@angular/core';
import { Router } from '@angular/router';
import { catchError, throwError } from 'rxjs';

import { AppError } from '@core/errors/app-error';
import { SessionService } from '@core/session/session.service';
import { PendingRedirectService } from '@core/auth/pending-redirect.service';


const AUTH_BYPASS_PATHS = ['/auth/login', '/auth/bootstrap'];

export const errorInterceptor: HttpInterceptorFn = (req, next) => {
  const session = inject(SessionService);
  const router = inject(Router);
  const pendingRedirect = inject(PendingRedirectService);

  return next(req).pipe(
    catchError((err: HttpErrorResponse) => {
      if (
        err.status === 403 &&
        (err.error as { error?: string } | null)?.error === 'password_change_required' &&
        session.isLoggedIn()
      ) {
        if (!session.mustChangePassword()) {
          session.markMustChangePassword();
          pendingRedirect.clear();
          void router.navigateByUrl('/identity/change-password', { replaceUrl: true });
        }
      }

      if (err.status === 401 && !AUTH_BYPASS_PATHS.some((p) => req.url.includes(p))) {
        if (session.isLoggedIn()) {
          pendingRedirect.clear();
          session.clear();
          void router.navigateByUrl('/identity/login', { replaceUrl: true });
        }
      }

      const body = err.error as
        | (Partial<AppError> & { description?: string })
        | undefined;
      const appError: AppError = {
        error: body?.error ?? 'unknown_error',
        message: body?.description ?? body?.message ?? err.message,
      };
      const rawBody = err.error instanceof Blob ? { raw: err.error } : {};
      return throwError(() => ({ status: err.status, ...appError, ...rawBody }));
    }),
  );
};
