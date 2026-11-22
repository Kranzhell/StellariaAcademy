import { beforeEach, describe, expect, it, vi } from 'vitest';

import { TestBed } from '@angular/core/testing';
import { provideRouter, Router, UrlTree } from '@angular/router';
import { Observable, of, throwError } from 'rxjs';

import { Role } from '@core/auth/permissions';
import { SessionService } from '@core/session/session.service';
import { GradingScopeService } from '@features/grading/grading-scope.service';
import { MyScopeResponse } from '@features/grading/grading.types';
import { ToastService } from '@shared/toast/toast.service';

import { homeroomGuard } from './homeroom.guard';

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

const scopeOf = (isHomeroom: boolean): MyScopeResponse => ({
  stages: [],
  course_subjects: [],
  is_homeroom: isHomeroom,
});

describe('homeroomGuard', () => {
  let scope$: Observable<MyScopeResponse>;

  beforeEach(() => {
    sessionStorage.clear();
    scope$ = of(scopeOf(true));
    TestBed.configureTestingModule({
      providers: [
        provideRouter([]),
        { provide: GradingScopeService, useValue: { get myScope$() { return scope$; } } },
      ],
    });
    TestBed.inject(Router);
  });

  async function run(): Promise<boolean | UrlTree> {
    return TestBed.runInInjectionContext(() =>
      homeroomGuard()({} as never, {} as never),
    ) as Promise<boolean | UrlTree>;
  }

  it('permite a dirección sin consultar el alcance docente', async () => {
    loginAs(Role.Director);
    scope$ = throwError(() => ({ status: 0 }));

    expect(await run()).toBe(true);
  });

  it('permite al Docente Guía', async () => {
    loginAs(Role.Teacher);

    expect(await run()).toBe(true);
  });

  it('avisa y redirige al especialista a la Planilla de Notas', async () => {
    loginAs(Role.Teacher);
    scope$ = of(scopeOf(false));
    const info = vi.spyOn(TestBed.inject(ToastService), 'info');

    const result = await run();

    expect(result).toBeInstanceOf(UrlTree);
    expect((result as UrlTree).toString()).toBe('/grading/gradebook');
    expect(info).toHaveBeenCalledWith(
      'Solo el Docente Guía puede ver esta vista. Te llevamos a tu Planilla de Notas.',
    );
  });

  it('redirige a /dashboard con toast de conexión si falla el scope (LAN caída)', async () => {
    loginAs(Role.Teacher);
    scope$ = throwError(() => ({ status: 0 }));
    const info = vi.spyOn(TestBed.inject(ToastService), 'info');

    const result = await run();

    expect(result).toBeInstanceOf(UrlTree);
    expect((result as UrlTree).toString()).toBe('/dashboard');
    expect(info).toHaveBeenCalledWith(
      'No se pudo verificar tu alcance. Revisa la conexión con el servidor.',
    );
  });
});
