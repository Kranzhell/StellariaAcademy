import { describe, expect, it, vi, beforeEach } from 'vitest';

import { TestBed } from '@angular/core/testing';
import { provideRouter, Router, UrlTree } from '@angular/router';

import { Permission } from '@core/auth/permissions';
import { SessionService } from '@core/session/session.service';
import { ToastService } from '@shared/toast/toast.service';

import { permissionGuard } from './permission.guard';

function loginAs(role: 'director' | 'teacher'): void {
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

describe('permissionGuard', () => {
  beforeEach(() => {
    sessionStorage.clear();
    TestBed.configureTestingModule({ providers: [provideRouter([])] });
    TestBed.inject(Router);
  });

  function run(permission: Permission): boolean | UrlTree {
    return TestBed.runInInjectionContext(() =>
      permissionGuard([permission])({} as never, {} as never),
    ) as boolean | UrlTree;
  }

  it('allows navigation when the session has the permission', () => {
    loginAs('director');

    expect(run(Permission.EmployeeRead)).toBe(true);
  });

  it('redirects to /dashboard and explains why when the permission is missing', () => {
    loginAs('teacher');
    const toast = TestBed.inject(ToastService);
    const info = vi.spyOn(toast, 'info');

    const result = run(Permission.EmployeeRead);

    expect(result).toBeInstanceOf(UrlTree);
    expect((result as UrlTree).toString()).toBe('/dashboard');
    expect(info).toHaveBeenCalledWith('No tienes permisos para acceder a esta sección.');
  });
});
