import { TestBed } from '@angular/core/testing';
import { provideRouter, UrlTree, type ActivatedRouteSnapshot, type RouterStateSnapshot } from '@angular/router';
import { beforeEach, describe, expect, it } from 'vitest';

import { SessionService } from '@core/session/session.service';

import { passwordChangeRequiredGuard, passwordChangeScreenGuard } from './password-change.guard';

describe('guards de cambio obligatorio', () => {
  let session: SessionService;

  beforeEach(() => {
    sessionStorage.clear();
    TestBed.configureTestingModule({ providers: [provideRouter([])] });
    session = TestBed.inject(SessionService);
    session.start({
      token: 'jwt-test',
      username: 'docente',
      expires_at: '2030-01-01T00:00:00Z',
      user_id: '00000000-0000-0000-0000-000000000001',
      employee_id: null,
      email: 'docente@example.com',
      role: 'teacher',
      must_change_password: true,
    });
  });

  function run(guard: typeof passwordChangeRequiredGuard): boolean | UrlTree {
    return TestBed.runInInjectionContext(() =>
      guard({} as ActivatedRouteSnapshot, { url: '/grading' } as RouterStateSnapshot),
    ) as boolean | UrlTree;
  }

  it('redirige cualquier ruta del shell al cambio cuando el flag está activo', () => {
    const result = run(passwordChangeRequiredGuard);
    expect(result).toBeInstanceOf(UrlTree);
    expect((result as UrlTree).toString()).toBe('/identity/change-password');
  });

  it('permite la pantalla de cambio y la devuelve al panel cuando el flag ya se limpió', () => {
    expect(run(passwordChangeScreenGuard)).toBe(true);
    session.clearMustChangePassword();
    expect(run(passwordChangeRequiredGuard)).toBe(true);
    expect((run(passwordChangeScreenGuard) as UrlTree).toString()).toBe('/dashboard');
  });

  it('sin sesión la pantalla de cambio vuelve al login', () => {
    session.clear();
    expect((run(passwordChangeScreenGuard) as UrlTree).toString()).toBe('/identity/login');
  });
});
