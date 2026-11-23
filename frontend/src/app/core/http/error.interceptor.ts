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
// AppError estable con la forma `{ status, error: <code>, message: <texto> }`.
// En 401 limpia la sesion y redirige a /identity/login, salvo en los propios
// endpoints de auth (login, bootstrap) donde un 401 indica credenciales
// invalidas y debe llegar al componente como cualquier otro error.
//
// Los componentes NO deben leer este objeto a mano: usan
// `getApiErrorMessage(err, fallback)` y `getApiErrorCode(err)` de
// `@core/errors/api-error`, que toleran tanto esta forma como un
// `HttpErrorResponse` crudo.
// =============================================================================

const AUTH_BYPASS_PATHS = ['/auth/login', '/auth/bootstrap'];

export const errorInterceptor: HttpInterceptorFn = (req, next) => {
  const session = inject(SessionService);
  const router = inject(Router);
  const pendingRedirect = inject(PendingRedirectService);

  return next(req).pipe(
    catchError((err: HttpErrorResponse) => {
      // El Director pudo resetear la clave mientras esta pestaña seguía abierta:
      // el backend responde 403 con este código exacto (`error`, nunca `code`).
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
        // Solo la primera respuesta 401 cierra la sesión: varias peticiones en
        // vuelo pueden expirar a la vez y no queremos navegaciones duplicadas.
        if (session.isLoggedIn()) {
          pendingRedirect.clear();
          session.clear();
          // Al caducar la sesión NO se recuerda la ruta anterior: el reingreso
          // empieza en el panel. `replaceUrl` descarta la ruta rota del historial
          // para que el login no dependa de recargar con F5.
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
      // Con `responseType: 'blob'` el cuerpo es un Blob y el interceptor no
      // puede leerlo aquí: se preserva para que la capa de descarga decodifique
      // el JSON de error del backend y muestre su mensaje real.
      const rawBody = err.error instanceof Blob ? { raw: err.error } : {};
      return throwError(() => ({ status: err.status, ...appError, ...rawBody }));
    }),
  );
};
