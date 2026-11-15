import { HttpErrorResponse } from '@angular/common/http';

import { getApiErrorCode, getApiErrorMessage, getApiErrorStatus } from './api-error';

describe('api-error helpers', () => {
  const interceptorShape = {
    status: 409,
    error: 'course_capacity_exceeded',
    message: 'El curso no tiene cupo disponible.',
  };

  const rawHttpError = new HttpErrorResponse({
    status: 409,
    error: { error: 'course_capacity_exceeded', description: 'El curso no tiene cupo disponible.' },
  });

  it('reads the interceptor shape', () => {
    expect(getApiErrorCode(interceptorShape)).toBe('course_capacity_exceeded');
    expect(getApiErrorMessage(interceptorShape, 'fallback')).toBe(
      'El curso no tiene cupo disponible.',
    );
    expect(getApiErrorStatus(interceptorShape)).toBe(409);
  });

  it('reads a raw HttpErrorResponse with the backend body', () => {
    expect(getApiErrorCode(rawHttpError)).toBe('course_capacity_exceeded');
    expect(getApiErrorMessage(rawHttpError, 'fallback')).toBe(
      'El curso no tiene cupo disponible.',
    );
    expect(getApiErrorStatus(rawHttpError)).toBe(409);
  });

  it('falls back when the error carries no description', () => {
    expect(getApiErrorMessage({ status: 500 }, 'No se pudo cargar.')).toBe('No se pudo cargar.');
    expect(getApiErrorMessage(null, 'No se pudo cargar.')).toBe('No se pudo cargar.');
    expect(getApiErrorCode({ status: 500 })).toBeNull();
    expect(getApiErrorStatus(undefined)).toBeNull();
  });
});
