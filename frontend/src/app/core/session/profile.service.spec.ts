import { TestBed } from '@angular/core/testing';
import { provideHttpClient, withInterceptors } from '@angular/common/http';
import { HttpTestingController, provideHttpClientTesting } from '@angular/common/http/testing';

import { Role } from '@core/auth/permissions';
import { baseUrlInterceptor } from '@core/http/base-url.interceptor';
import { CurrentUserProfile } from '@features/identity/identity.types';
import { environment } from '@env/environment';

import { ProfileService } from './profile.service';
import { SessionService } from './session.service';

function profile(name: string): CurrentUserProfile {
  return {
    user_id: '00000000-0000-0000-0000-0000000000b0',
    username: name,
    email: `${name}@stellaria.local`,
    role: Role.Director,
    employee_id: null,
    first_names: name,
    last_names: 'Apellido',
  };
}

describe('ProfileService', () => {
  let service: ProfileService;
  let session: SessionService;
  let http: HttpTestingController;

  beforeEach(() => {
    sessionStorage.clear();
    TestBed.configureTestingModule({
      providers: [
        provideHttpClient(withInterceptors([baseUrlInterceptor])),
        provideHttpClientTesting(),
      ],
    });
    session = TestBed.inject(SessionService);
    session.start({
      token: 'jwt-fake',
      username: 'director',
      expires_at: '2030-01-01T00:00:00Z',
      user_id: '00000000-0000-0000-0000-0000000000b0',
      employee_id: null,
      email: 'director@stellaria.local',
      role: Role.Director,
    });
    service = TestBed.inject(ProfileService);
    http = TestBed.inject(HttpTestingController);
  });

  afterEach(() => http.verify());

  it('hace la primera petición de forma síncrona y cachea el perfil', () => {
    const received: Array<CurrentUserProfile | null> = [];
    service.profile$.subscribe((value) => received.push(value));

    const request = http.expectOne(`${environment.apiBaseUrl}/auth/current`);
    expect(request.request.method).toBe('GET');
    request.flush(profile('Ana'));

    expect(received[0]?.first_names).toBe('Ana');
    expect(service.profile()?.username).toBe('Ana');
    expect(service.firstName()).toBe('Ana');

    // Un nuevo suscriptor no dispara otra petición (shareReplay refCount:false).
    service.profile$.subscribe();
    http.expectNone(`${environment.apiBaseUrl}/auth/current`);
  });

  it('no pide /auth/current sin sesión: un 401 no provoca un segundo 401', () => {
    http.expectOne(`${environment.apiBaseUrl}/auth/current`).flush(profile('Ana'));

    session.clear();
    TestBed.flushEffects();

    // Al caducar la sesión el perfil pasa a null sin nueva petición HTTP.
    expect(service.profile()).toBeNull();
    http.expectNone(`${environment.apiBaseUrl}/auth/current`);

    session.start({
      token: 'jwt-nuevo',
      username: 'nuevo',
      expires_at: '2030-01-01T00:00:00Z',
      user_id: '00000000-0000-0000-0000-0000000000c1',
      employee_id: null,
      email: 'nuevo@stellaria.local',
      role: Role.Director,
    });
    TestBed.flushEffects();

    http.expectOne(`${environment.apiBaseUrl}/auth/current`).flush(profile('Nuevo'));
    expect(service.profile()?.first_names).toBe('Nuevo');
  });

  it('refresh() invalida la caché y vuelve a consultar /auth/current', () => {
    http.expectOne(`${environment.apiBaseUrl}/auth/current`).flush(profile('Ana'));
    expect(service.profile()?.username).toBe('Ana');

    service.refresh();

    http.expectOne(`${environment.apiBaseUrl}/auth/current`).flush(profile('Berta'));
    expect(service.profile()?.username).toBe('Berta');
  });

  it('re-suscribe al cambiar de usuario (logout/login) y degrada en errores', () => {
    http.expectOne(`${environment.apiBaseUrl}/auth/current`).flush(profile('Ana'));

    session.clear();
    session.start({
      token: 'jwt-otro',
      username: 'otro',
      expires_at: '2030-01-01T00:00:00Z',
      user_id: '00000000-0000-0000-0000-0000000000c0',
      employee_id: null,
      email: 'otro@stellaria.local',
      role: Role.Director,
    });
    TestBed.flushEffects();

    http.expectOne(`${environment.apiBaseUrl}/auth/current`).flush(
      { error: 'forbidden' },
      { status: 403, statusText: 'Forbidden' },
    );
    expect(service.profile()).toBeNull();
    expect(service.firstName()).toBe('otro');
  });
});
