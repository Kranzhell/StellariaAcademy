import { HttpClient, provideHttpClient, withInterceptors } from '@angular/common/http';
import { HttpTestingController, provideHttpClientTesting } from '@angular/common/http/testing';
import { TestBed } from '@angular/core/testing';
import { provideRouter, Router } from '@angular/router';
import { beforeEach, describe, expect, it, vi } from 'vitest';

import { SessionService } from '@core/session/session.service';

import { errorInterceptor } from './error.interceptor';

describe('errorInterceptor', () => {
  let http: HttpTestingController;
  let session: SessionService;
  let router: Router;

  beforeEach(() => {
    sessionStorage.clear();
    TestBed.configureTestingModule({
      providers: [
        provideHttpClient(withInterceptors([errorInterceptor])),
        provideHttpClientTesting(),
        provideRouter([]),
      ],
    });
    http = TestBed.inject(HttpTestingController);
    session = TestBed.inject(SessionService);
    router = TestBed.inject(Router);
  });

  it('normalizes the backend body to { status, error, message }', () => {
    let received: unknown;
    TestBed.inject(HttpClient)
      .get('/courses')
      .subscribe({ error: (err) => (received = err) });

    http.expectOne('/courses').flush(
      { error: 'course_capacity_exceeded', description: 'El curso no tiene cupo disponible.' },
      { status: 409, statusText: 'Conflict' },
    );

    expect(received).toEqual({
      status: 409,
      error: 'course_capacity_exceeded',
      message: 'El curso no tiene cupo disponible.',
    });
  });

  it('preserves the raw Blob so PDF downloads can show the backend error', () => {
    let received: { raw?: Blob } | undefined;
    const raw = new Blob([JSON.stringify({ error: 'forbidden', description: 'Sin acceso' })], {
      type: 'application/json',
    });

    TestBed.inject(HttpClient)
      .get('/courses/1/report-cards/pdf', { responseType: 'blob' })
      .subscribe({ error: (err) => (received = err) });

    http.expectOne('/courses/1/report-cards/pdf').flush(raw, {
      status: 403,
      statusText: 'Forbidden',
    });

    expect(received?.raw).toBe(raw);
  });

  it('clears the session and redirects to login on 401 outside auth endpoints', () => {
    session.start({
      token: 'jwt-test',
      username: 'director',
      expires_at: '2030-01-01T00:00:00Z',
      user_id: '00000000-0000-0000-0000-000000000001',
      employee_id: null,
      email: 'director@example.com',
      role: 'director',
    });
    const navigate = vi.spyOn(router, 'navigate').mockResolvedValue(true);

    TestBed.inject(HttpClient)
      .get('/courses')
      .subscribe({ error: () => undefined });

    http.expectOne('/courses').flush(
      { error: 'unauthorized', description: 'token inválido' },
      { status: 401, statusText: 'Unauthorized' },
    );

    expect(session.isLoggedIn()).toBe(false);
    expect(navigate).toHaveBeenCalledWith(['/identity/login']);
  });

  it('delivers 401 from /auth/login to the caller without touching the session', () => {
    const navigate = vi.spyOn(router, 'navigate').mockResolvedValue(true);
    let received: { error?: string } | undefined;

    TestBed.inject(HttpClient)
      .post('/auth/login', { identifier: 'ada@example.com', password: 'x' })
      .subscribe({ error: (err) => (received = err) });

    http.expectOne('/auth/login').flush(
      { error: 'invalid_credentials', description: 'Invalid email or password' },
      { status: 401, statusText: 'Unauthorized' },
    );

    expect(received?.error).toBe('invalid_credentials');
    expect(navigate).not.toHaveBeenCalled();
  });
});
