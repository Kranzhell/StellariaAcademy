import { ComponentFixture, TestBed } from '@angular/core/testing';
import { provideHttpClient, withInterceptors } from '@angular/common/http';
import { HttpTestingController, provideHttpClientTesting } from '@angular/common/http/testing';
import { provideRouter } from '@angular/router';

import { Role } from '@core/auth/permissions';
import { baseUrlInterceptor } from '@core/http/base-url.interceptor';
import { SessionService } from '@core/session/session.service';
import { CurrentUserProfile } from '@features/identity/identity.types';
import { environment } from '@env/environment';

import { HomeComponent } from './home.component';

describe('HomeComponent', () => {
  let fixture: ComponentFixture<HomeComponent>;
  let http: HttpTestingController;

  function profile(firstNames: string | null): CurrentUserProfile {
    return {
      user_id: '00000000-0000-0000-0000-0000000000b0',
      username: 'maria.lopez',
      email: 'maria.lopez@stellaria.local',
      role: Role.Director,
      employee_id: null,
      first_names: firstNames,
      last_names: 'López',
    };
  }

  async function configure(firstNames: string | null = 'María Elena'): Promise<void> {
    sessionStorage.clear();
    await TestBed.configureTestingModule({
      imports: [HomeComponent],
      providers: [
        provideRouter([]),
        provideHttpClient(withInterceptors([baseUrlInterceptor])),
        provideHttpClientTesting(),
      ],
    }).compileComponents();

    TestBed.inject(SessionService).start({
      token: 'jwt-fake',
      username: 'maria.lopez',
      expires_at: '2030-01-01T00:00:00Z',
      user_id: '00000000-0000-0000-0000-0000000000b0',
      employee_id: null,
      email: 'maria.lopez@stellaria.local',
      role: Role.Director,
    });

    fixture = TestBed.createComponent(HomeComponent);
    http = TestBed.inject(HttpTestingController);
    fixture.detectChanges();
    http.expectOne(`${environment.apiBaseUrl}/auth/current`).flush(profile(firstNames));
    fixture.detectChanges();
  }

  afterEach(() => http.verify());

  it('saluda con el nombre real del perfil', async () => {
    await configure('María Elena');
    expect((fixture.nativeElement as HTMLElement).textContent).toContain('Hola, María');
  });

  it('cae al alias del JWT si el perfil no trae first_names', async () => {
    await configure(null);
    expect((fixture.nativeElement as HTMLElement).textContent).toContain('Hola, Maria');
  });
});
