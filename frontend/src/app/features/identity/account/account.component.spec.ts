import { TestBed, ComponentFixture } from '@angular/core/testing';
import { provideHttpClient, withInterceptors } from '@angular/common/http';
import { HttpTestingController, provideHttpClientTesting } from '@angular/common/http/testing';
import { By } from '@angular/platform-browser';

import { Role } from '@core/auth/permissions';
import { baseUrlInterceptor } from '@core/http/base-url.interceptor';
import { SessionService } from '@core/session/session.service';
import { environment } from '@env/environment';
import { CurrentUserProfile } from '../identity.types';

import { AccountComponent } from './account.component';

const profile: CurrentUserProfile = {
  user_id: '00000000-0000-0000-0000-0000000000b0',
  username: 'm.lopez',
  email: 'maria.lopez@stellaria.local',
  role: Role.Teacher,
  employee_id: '00000000-0000-0000-0000-0000000000b1',
  first_names: 'María Elena',
  last_names: 'López',
  document_type: 'V',
  document_number: '15432890',
  position: 'Docente de Aula',
  specialty: null,
  employee_type: 'teacher',
};

function text(testId: string): string {
  return (fixture.nativeElement as HTMLElement).querySelector(`[data-testid="${testId}"]`)?.textContent?.trim() ?? '';
}

let fixture: ComponentFixture<AccountComponent>;
let http: HttpTestingController;

function flushProfile(payload: CurrentUserProfile = profile): void {
  const request = http.expectOne(`${environment.apiBaseUrl}/auth/current`);
  expect(request.request.method).toBe('GET');
  request.flush(payload);
  fixture.detectChanges();
}

function input(testId: string): HTMLInputElement {
  return fixture.debugElement.query(By.css(`[data-testid="${testId}"]`)).nativeElement as HTMLInputElement;
}

function typeInto(testId: string, value: string): void {
  const field = input(testId);
  field.value = value;
  field.dispatchEvent(new Event('input'));
  fixture.detectChanges();
}

async function configure(payload: CurrentUserProfile = profile): Promise<void> {
  sessionStorage.clear();
  await TestBed.configureTestingModule({
    imports: [AccountComponent],
    providers: [
      provideHttpClient(withInterceptors([baseUrlInterceptor])),
      provideHttpClientTesting(),
    ],
  }).compileComponents();

  TestBed.inject(SessionService).start({
    token: 'jwt-fake',
    username: profile.username,
    expires_at: '2030-01-01T00:00:00Z',
    user_id: profile.user_id,
    employee_id: profile.employee_id,
    email: profile.email,
    role: Role.Teacher,
  });

  fixture = TestBed.createComponent(AccountComponent);
  http = TestBed.inject(HttpTestingController);
  fixture.detectChanges();
  flushProfile(payload);
}

describe('AccountComponent', () => {
  afterEach(() => http.verify());

  it('muestra el perfil real (nombre con Prof., badge, documento tabular y cargo)', async () => {
    await configure();
    expect(text('account-display-name')).toBe('Prof. María Elena López');
    expect(text('account-username')).toBe('m.lopez');
    expect(text('account-email')).toBe('maria.lopez@stellaria.local');
    expect(text('account-document')).toBe('V-15.432.890');
    expect(text('account-position')).toBe('Docente de Aula');
    expect(
      (fixture.nativeElement as HTMLElement).querySelector('[data-testid="account-document"]')?.className,
    ).toContain('tabular-nums');
    expect((fixture.nativeElement as HTMLElement).textContent).toContain('Docente');
    expect((fixture.nativeElement as HTMLElement).textContent).toContain(
      'Para corregir tus datos personales',
    );
    expect((fixture.nativeElement as HTMLElement).textContent).toContain('Sesión activa');
  });

  it('usa la especialidad cuando no hay cargo y degrada al alias sin perfil', async () => {
    await configure({
      ...profile,
      first_names: null,
      last_names: null,
      position: null,
      specialty: 'Inglés',
      document_number: null,
    });
    expect(text('account-display-name')).toBe('Prof. m.lopez');
    expect(text('account-position')).toBe('Inglés');
    expect(text('account-document')).toBe('V');
  });

  it('cada campo tiene su propio toggle de ojo con stl-icon', async () => {
    await configure();
    for (const field of ['current', 'next', 'confirm']) {
      const fieldInput = input(field === 'next' ? 'new-password' : `${field}-password`);
      const toggle = fixture.debugElement.query(By.css(`[data-testid="toggle-${field}"]`))
        .nativeElement as HTMLButtonElement;
      expect(fieldInput.type).toBe('password');
      expect(toggle.getAttribute('aria-label')).toBe('Mostrar contraseña');
      // El ojo se pinta con <stl-icon> (SVG nativo, sin [innerHTML]).
      expect(toggle.querySelector('stl-icon svg')).not.toBeNull();
      toggle.click();
      fixture.detectChanges();
      expect(fieldInput.type).toBe('text');
      expect(toggle.getAttribute('aria-label')).toBe('Ocultar contraseña');
    }
  });

  it('el submit solo se deshabilita mientras envía y valida antes de pedir', async () => {
    await configure();
    const button = fixture.debugElement.query(By.css('[data-testid="submit-password"]'))
      .nativeElement as HTMLButtonElement;
    expect(button.disabled).toBe(false);

    fixture.componentInstance.onSubmit();
    fixture.detectChanges();
    expect(input('current-password').getAttribute('aria-invalid')).toBe('true');
    http.expectNone(`${environment.apiBaseUrl}/auth/change-password`);
  });

  it('envía el cambio, limpia el formulario y mantiene la sesión abierta', async () => {
    await configure();
    typeInto('current-password', 'Stellaria2026!');
    typeInto('new-password', 'NuevaClave2026!');
    typeInto('confirm-password', 'NuevaClave2026!');

    fixture.componentInstance.onSubmit();
    fixture.detectChanges();

    const request = http.expectOne(`${environment.apiBaseUrl}/auth/change-password`);
    expect(request.request.method).toBe('POST');
    expect(request.request.body).toEqual({
      current_password: 'Stellaria2026!',
      new_password: 'NuevaClave2026!',
    });
    expect(
      (fixture.debugElement.query(By.css('[data-testid="submit-password"]')).nativeElement as HTMLButtonElement)
        .disabled,
    ).toBe(true);
    request.flush(null);

    fixture.detectChanges();
    expect(input('current-password').value).toBe('');
    expect(input('new-password').value).toBe('');
    expect(input('confirm-password').value).toBe('');
    expect(input('current-password').getAttribute('aria-invalid')).toBeNull();
    expect((fixture.nativeElement as HTMLElement).textContent).toContain(
      'Contraseña actualizada correctamente',
    );
    expect(TestBed.inject(SessionService).isLoggedIn()).toBe(true);
  });

  it('muestra error inline cuando la contraseña actual no coincide', async () => {
    await configure();
    typeInto('current-password', 'Incorrecta123!');
    typeInto('new-password', 'NuevaClave2026!');
    typeInto('confirm-password', 'NuevaClave2026!');

    fixture.componentInstance.onSubmit();
    http
      .expectOne(`${environment.apiBaseUrl}/auth/change-password`)
      .flush(
        { error: 'invalid_current_password', description: 'Current password is incorrect' },
        { status: 400, statusText: 'Bad Request' },
      );
    fixture.detectChanges();

    expect(text('current-password-error')).toContain('La contraseña actual no coincide');
    expect(input('current-password').getAttribute('aria-invalid')).toBe('true');
    expect((fixture.nativeElement as HTMLElement).textContent).not.toContain(
      'Contraseña actualizada correctamente',
    );
  });

  it('da un mensaje accionable cuando la LAN no responde', async () => {
    await configure();
    typeInto('current-password', 'Stellaria2026!');
    typeInto('new-password', 'NuevaClave2026!');
    typeInto('confirm-password', 'NuevaClave2026!');

    fixture.componentInstance.onSubmit();
    http
      .expectOne(`${environment.apiBaseUrl}/auth/change-password`)
      .flush(null, { status: 0, statusText: 'Unknown Error' });
    fixture.detectChanges();

    expect((fixture.nativeElement as HTMLElement).textContent).toContain('Revisa la red local');
    expect(
      (fixture.debugElement.query(By.css('[data-testid="submit-password"]')).nativeElement as HTMLButtonElement)
        .disabled,
    ).toBe(false);
  });
});
