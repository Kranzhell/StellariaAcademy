import { TestBed } from '@angular/core/testing';
import { provideHttpClient } from '@angular/common/http';
import { provideHttpClientTesting } from '@angular/common/http/testing';
import { provideRouter, Router } from '@angular/router';
import { beforeEach, describe, expect, it } from 'vitest';

import { Role } from '@core/auth/permissions';
import { SessionService } from '@core/session/session.service';
import routes from './scheduling.routes';

describe('scheduling.routes — redirección de la raíz', () => {
  beforeEach(() => {
    sessionStorage.clear();
    TestBed.configureTestingModule({
      providers: [
        provideRouter([
          { path: 'scheduling', children: routes },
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
    it(`/scheduling redirige a /scheduling/schedule-slots para ${role}`, async () => {
      startSession(role);
      const router = TestBed.inject(Router);

      await router.navigateByUrl('/scheduling');

      expect(router.url).toBe('/scheduling/schedule-slots');
      expect(router.getCurrentNavigation()).toBeNull();
    });
  }

  it('el docente acaba en su Mi Horario (destino permitido) y no en el administrativo', async () => {
    startSession(Role.Teacher);
    const router = TestBed.inject(Router);

    await router.navigateByUrl('/scheduling');

    expect(router.url).toBe('/scheduling/schedule-slots');
  });

  it('las antiguas rutas de Aulas redirigen a Horarios para todos los roles', async () => {
    for (const role of [Role.Director, Role.Teacher]) {
      startSession(role);
      const router = TestBed.inject(Router);

      await router.navigateByUrl('/scheduling/classrooms');

      expect(router.url).toBe('/scheduling/schedule-slots');
      sessionStorage.clear();
    }
  });
});
