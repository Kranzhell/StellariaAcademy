import { HttpErrorResponse, HttpInterceptorFn } from '@angular/common/http';
import { catchError, throwError } from 'rxjs';
import { AppError } from '@core/errors/app-error';

export const errorInterceptor: HttpInterceptorFn = (req, next) => {
  return next(req).pipe(
    catchError((err: HttpErrorResponse) => {
      const body = err.error as Partial<AppError> | undefined;
      const appError: AppError = {
        error: body?.error ?? 'unknown_error',
        message: body?.message ?? err.message,
      };
      return throwError(() => ({ status: err.status, ...appError }));
    }),
  );
};
