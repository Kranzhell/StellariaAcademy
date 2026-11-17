import { beforeEach, describe, expect, it, vi } from 'vitest';

import { TestBed } from '@angular/core/testing';
import { provideRouter, Router, UrlTree } from '@angular/router';

import { Role } from '@core/auth/permissions';
import { SessionService } from '@core/session/session.service';
import { ToastService } from '@shared/toast/toast.service';

import { roleGuard } from './role.guard';

function loginAs(role: Role): void {
  TestBed.inject(SessionService).start({
    token: 'jwt-test',
    username: role,
    expires_at: '2030-01-01T00:00:00Z',
    user_id: '00000000-0000-0000-0000-000000000001',
    employee_id: null,
    email: `${role}@example.com`,
    role,
  });
}

describe('roleGuard', () => {
  beforeEach(() => {
    sessionStorage.clear();
    TestBed.configureTestingModule({ providers: [provideRouter([])] });
    TestBed.inject(Router);
  });

  function run(): boolean | UrlTree {
    return TestBed.runInInjectionContext(() =>
      roleGuard([Role.Director, Role.Coordinator, Role.Administrative])(
        {} as never,
        {} as never,
      ),
    ) as boolean | UrlTree;
  }

  it('permite a dirección acceder a los listados avanzados', () => {
    loginAs(Role.Director);
    expect(run()).toBe(true);
  });

  it('avisa con un toast y redirige al docente a la Planilla de Notas', () => {
    loginAs(Role.Teacher);
    const info = vi.spyOn(TestBed.inject(ToastService), 'info');

    const result = run();

    expect(result).toBeInstanceOf(UrlTree);
    expect((result as UrlTree).toString()).toBe('/grading/gradebook');
    expect(info).toHaveBeenCalledWith(
      'Esa vista es administrativa. Te llevamos a tu Planilla de Notas.',
    );
  });
});
