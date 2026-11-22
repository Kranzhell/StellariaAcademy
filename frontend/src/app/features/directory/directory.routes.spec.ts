import { TestBed } from '@angular/core/testing';
import { provideHttpClient } from '@angular/common/http';
import { provideHttpClientTesting } from '@angular/common/http/testing';
import { provideRouter, Router } from '@angular/router';
import { beforeEach, describe, expect, it } from 'vitest';

import { Role } from '@core/auth/permissions';
import { SessionService } from '@core/session/session.service';
import routes from './directory.routes';

describe('directory.routes — redirección de la raíz', () => {
  beforeEach(() => {
    sessionStorage.clear();
    TestBed.configureTestingModule({
      providers: [
        provideRouter([
          { path: 'directory', children: routes },
          { path: 'grading/gradebook', children: [] },
        ]),
        provideHttpClient(),
        provideHttpClientTesting(),
      ],
    });
  });

  function startSession(role: Role): void {
    TestBed.inject(SessionService).start({
      token: 'jwt-fake',
      username: role,
      expires_at: '2030-01-01T00:00:00Z',
      user_id: '00000000-0000-0000-0000-0000000000b0',
      employee_id: '00000000-0000-0000-0000-0000000000b1',
      email: `${role}@example.com`,
      role,
    });
  }

  for (const role of [Role.Director, Role.Coordinator, Role.Administrative]) {
    it(`/directory redirige a /directory/students para ${role}`, async () => {
      startSession(role);
      const router = TestBed.inject(Router);

      await router.navigateByUrl('/directory');

      expect(router.url).toBe('/directory/students');
      expect(router.getCurrentNavigation()).toBeNull();
    });
  }

  it('el docente sigue siendo redirigido por el guard del padre', async () => {
    startSession(Role.Teacher);
    const router = TestBed.inject(Router);

    await router.navigateByUrl('/directory');

    expect(router.url).toBe('/grading/gradebook');
  });

  it('el docente guía conserva el acceso a la ficha del estudiante', async () => {
    startSession(Role.Teacher);
    const router = TestBed.inject(Router);

    await router.navigateByUrl('/directory/students/00000000-0000-0000-0000-0000000000d1');

    expect(router.url).toBe('/directory/students/00000000-0000-0000-0000-0000000000d1');
  });
});
