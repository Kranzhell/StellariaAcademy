import { HttpErrorResponse } from '@angular/common/http';

import {
  OFFLINE_ERROR_MESSAGE,
  getApiErrorCode,
  getApiErrorMessage,
  getApiErrorStatus,
} from './api-error';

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

  it('returns the canonical offline message for status 0, ignoring err.message', () => {
    const offline = {
      status: 0,
      error: 'unknown_error',
      message: 'Http failure response for http://127.0.0.1:3000/api/v1/school-profile: 0 Unknown Error',
    };
    expect(getApiErrorStatus(offline)).toBe(0);
    expect(getApiErrorMessage(offline, 'No se pudo guardar.')).toBe(OFFLINE_ERROR_MESSAGE);
  });

  it('prefers the backend description on a 404', () => {
    const notFound = new HttpErrorResponse({
      status: 404,
      error: { error: 'not_found', description: 'No se encontró el recurso solicitado.' },
    });
    expect(getApiErrorMessage(notFound, 'No se pudo cargar.')).toBe(
      'No se encontró el recurso solicitado.',
    );
  });

  it('falls back when the error has no status and no usable description', () => {
    expect(getApiErrorMessage({ error: { error: 'unknown_error' } }, 'No se pudo cargar.')).toBe(
      'No se pudo cargar.',
    );
  });
});
