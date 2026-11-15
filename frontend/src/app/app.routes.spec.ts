import { provideHttpClient } from '@angular/common/http';
import { TestBed } from '@angular/core/testing';
import { Router, provideRouter } from '@angular/router';

import { routes } from './app.routes';
import { SessionService } from './core/session/session.service';

// Regresión: la raíz "/" debe salir del shell vacío y llevar al panel
// (sesión activa) o al login (sin sesión). Antes se quedaba "pegada" en "/"
// porque la ruta "**" nunca se evaluaba.
describe('app routes — raíz "/"', () => {
  let router: Router;
  let session: SessionService;

  beforeEach(async () => {
    sessionStorage.clear();
    await TestBed.configureTestingModule({
      providers: [provideRouter(routes), provideHttpClient()],
    }).compileComponents();

    router = TestBed.inject(Router);
    session = TestBed.inject(SessionService);
  });

  it('redirige a /identity/login cuando no hay sesión', async () => {
    await router.navigateByUrl('/');

    expect(router.url).toBe('/identity/login');
  });

  it('redirige a /dashboard cuando hay sesión', async () => {
    session.start({
      token: 'jwt-fake',
      username: 'admin',
      email: 'admin@example.com',
      role: 'director',
      expires_at: '2026-07-06T12:00:00Z',
      user_id: '00000000-0000-0000-0000-000000000001',
      employee_id: '00000000-0000-0000-0000-000000000002',
    });

    await router.navigateByUrl('/');

    expect(router.url).toBe('/dashboard');
  });
});
