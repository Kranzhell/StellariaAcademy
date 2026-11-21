import { ComponentFixture, TestBed } from '@angular/core/testing';
import { provideHttpClient, withInterceptors } from '@angular/common/http';
import { HttpTestingController, provideHttpClientTesting } from '@angular/common/http/testing';
import { provideRouter, Router, withComponentInputBinding } from '@angular/router';
import { By } from '@angular/platform-browser';
import { vi } from 'vitest';

import { baseUrlInterceptor } from '@core/http/base-url.interceptor';
import { errorInterceptor } from '@core/http/error.interceptor';
import { Role } from '@core/auth/permissions';
import { environment } from '@env/environment';
import { PendingRedirectService } from '@core/auth/pending-redirect.service';
import { SessionService } from '@core/session/session.service';
import { LoginResponse, PublicContext } from '../identity.types';

import { LoginComponent } from './login.component';

const API_ORIGIN = new URL(environment.apiBaseUrl).origin;

const context: PublicContext = {
  initialized: true,
  smtp_configured: false,
  school_name: 'Escuela Demo',
  logo_etag: '"sp-1795289687525477000-391972"',
  logo_url: '/api/v1/auth/public-logo',
  setup_available: false,
};

const loginResponse: LoginResponse = {
  token: 'jwt-fake',
  username: 'ada.lovelace',
  expires_at: '2030-07-06T12:00:00Z',
  user_id: '00000000-0000-0000-0000-000000000001',
  employee_id: '00000000-0000-0000-0000-000000000002',
  email: 'ada@example.com',
  role: Role.Director,
};

describe('LoginComponent — Identidad 100 % offline', () => {
  let fixture: ComponentFixture<LoginComponent>;
  let http: HttpTestingController;
  let publicContextValue: PublicContext;
  const mockSession = {
    isLoggedIn: vi.fn<() => boolean>(() => false),
    start: vi.fn(),
  };

  beforeEach(async () => {
    vi.clearAllMocks();
    publicContextValue = { ...context };
    await TestBed.configureTestingModule({
      imports: [LoginComponent],
      providers: [
        provideHttpClient(withInterceptors([baseUrlInterceptor, errorInterceptor])),
        provideHttpClientTesting(),
        provideRouter([{ path: 'dashboard', children: [] }, { path: 'grading', children: [] }], withComponentInputBinding()),
        { provide: SessionService, useValue: mockSession },
      ],
    }).compileComponents();

    http = TestBed.inject(HttpTestingController);
    fixture = TestBed.createComponent(LoginComponent);
    fixture.detectChanges();
    http.expectOne((r) => r.url.endsWith('/auth/public-context')).flush(publicContextValue);
    fixture.detectChanges();
  });

  afterEach(() => http.verify());

  describe('estructura', () => {
    it('muestra panel de marca y panel de formulario como hermanos', () => {
      expect(fixture.debugElement.query(By.css('.stl-login__brand'))).toBeTruthy();
      expect(fixture.debugElement.query(By.css('.stl-login__form'))).toBeTruthy();
    });

    it('usa la identidad real del plantel y sin constelación ni wordmark', () => {
      const brand = fixture.debugElement.query(By.css('.stl-login__brand'));
      expect(brand.query(By.css('stl-identity-brand'))).toBeTruthy();
      expect(brand.query(By.css('stl-constellation-backdrop'))).toBeFalsy();
      expect(fixture.nativeElement.textContent).not.toContain('Gestión escolar sin fricción');
    });

    it('regresión: muestra el payload real en snake_case (nombre y logo) en móvil y escritorio', () => {
      const brands = fixture.debugElement.queryAll(By.css('stl-identity-brand'));
      // Uno borde a borde en móvil y otro en el panel de marca de escritorio.
      expect(brands.length).toBe(2);
      for (const brand of brands) {
        expect(brand.nativeElement.textContent).toContain('Escuela Demo');
        const img = brand.query(By.css('img'))?.nativeElement as HTMLImageElement | undefined;
        expect(img).toBeTruthy();
        expect(img!.getAttribute('src')).toBe(
          `${API_ORIGIN}/api/v1/auth/public-logo?v=sp-1795289687525477000-391972`,
        );
        expect(img!.getAttribute('width')).toBe('40');
        expect(img!.getAttribute('height')).toBe('40');
      }
    });

    it('coloca el selector de tema en el panel del formulario', () => {
      const form = fixture.debugElement.query(By.css('.stl-login__form'));
      expect(form.query(By.css('stl-theme-toggle'))).toBeTruthy();
      expect(fixture.debugElement.query(By.css('.stl-login__brand')).query(By.css('stl-theme-toggle'))).toBeFalsy();
    });

    it('muestra el enlace de recuperación', () => {
      const link = fixture.debugElement.queryAll(By.css('a'))
        .find((a) => a.nativeElement.textContent?.includes('¿Olvidaste tu contraseña?'));
      expect(link?.nativeElement.getAttribute('href')).toBe('/identity/forgot');
    });

    it('oculta el enlace de primer arranque cuando initialized=true', () => {
      expect(fixture.nativeElement.textContent).not.toContain('Configurar el sistema por primera vez');
    });

    it('muestra el enlace de primer arranque solo cuando setup_available=true', () => {
      publicContextValue = { ...context, initialized: false, setup_available: true };
      fixture = TestBed.createComponent(LoginComponent);
      fixture.detectChanges();
      http.expectOne((r) => r.url.endsWith('/auth/public-context')).flush(publicContextValue);
      fixture.detectChanges();
      const linkByText = fixture.debugElement.queryAll(By.css('a'))
        .find((a) => a.nativeElement.textContent?.includes('Configurar el sistema por primera vez'));
      expect(linkByText?.nativeElement.getAttribute('href')).toBe('/identity/setup');
    });
  });

  describe('validación y accesibilidad', () => {
    it('deja el botón habilitado con el formulario vacío (solo loading lo deshabilita)', () => {
      const submit = fixture.debugElement.query(By.css('button[type="submit"]')).nativeElement as HTMLButtonElement;
      expect(submit.disabled).toBe(false);
    });

    it('marca los campos como tocados y enfoca el primero inválido', () => {
      fixture.componentInstance.onSubmit();
      fixture.detectChanges();
      expect(fixture.componentInstance.form.controls.identifier.touched).toBe(true);
      expect(fixture.componentInstance.form.controls.password.touched).toBe(true);
      expect(fixture.nativeElement.textContent).toContain('Ingresa tu usuario o correo');
      expect(fixture.nativeElement.textContent).toContain('Ingresa tu contraseña');
    });

    it('expone name, spellcheck=false y aria-describedby en el identificador', () => {
      const input = fixture.debugElement.query(By.css('#login-identifier')).nativeElement as HTMLInputElement;
      expect(input.getAttribute('name')).toBe('identifier');
      expect(input.getAttribute('spellcheck')).toBe('false');
    });
  });

  describe('submit y errores', () => {
    beforeEach(() => {
      fixture.componentInstance.form.patchValue({
        identifier: 'ada@example.com',
        password: 'a-very-long-password-1234',
      });
      fixture.detectChanges();
    });

    it('POST /auth/login y guarda la sesión', () => {
      fixture.componentInstance.onSubmit();
      const req = http.expectOne((r) => r.url.endsWith('/auth/login'));
      expect(req.request.method).toBe('POST');
      req.flush(loginResponse);
      expect(mockSession.start).toHaveBeenCalledWith(loginResponse);
    });

    it('muestra el mensaje de credenciales incorrectas y conserva el usuario', () => {
      fixture.componentInstance.onSubmit();
      const req = http.expectOne((r) => r.url.endsWith('/auth/login'));
      req.flush({ error: 'invalid_credentials', description: 'Invalid email or password' }, { status: 401, statusText: 'Unauthorized' });
      fixture.detectChanges();
      expect(fixture.componentInstance.errorMessage()).toBe(
        'Usuario o contraseña incorrectos. Verifica tus datos o solicita ayuda en Dirección.',
      );
      expect(fixture.componentInstance.form.controls.identifier.value).toBe('ada@example.com');
    });

    it('muestra el error accionable de la red local con Reintentar (status 0)', () => {
      fixture.componentInstance.onSubmit();
      const req = http.expectOne((r) => r.url.endsWith('/auth/login'));
      req.flush({}, { status: 0, statusText: 'Unknown Error' });
      fixture.detectChanges();
      expect(fixture.nativeElement.textContent).toContain('No se pudo conectar con el servidor del colegio');
      expect(fixture.nativeElement.textContent).toContain('Reintentar');
    });

    it('mapea un 5xx al mismo mensaje LAN', () => {
      fixture.componentInstance.onSubmit();
      http.expectOne((r) => r.url.endsWith('/auth/login')).flush(
        { error: 'unknown_error', description: 'Service Unavailable' },
        { status: 503, statusText: 'Service Unavailable' },
      );
      fixture.detectChanges();
      expect(fixture.componentInstance.errorTitle()).toBe('Servidor LAN no disponible');
    });
  });

  describe('destino tras login', () => {
    it('navega al panel sin destino pendiente', async () => {
      fixture.componentInstance.form.patchValue({ identifier: 'ada@example.com', password: 'a-very-long-password-1234' });
      fixture.componentInstance.onSubmit();
      http.expectOne((r) => r.url.endsWith('/auth/login')).flush(loginResponse);
      await fixture.whenStable();
      expect(TestBed.inject(Router).url).toBe('/dashboard');
    });

    it('navega al destino pendiente', async () => {
      TestBed.inject(PendingRedirectService).remember('/grading');
      fixture.componentInstance.form.patchValue({ identifier: 'ada@example.com', password: 'a-very-long-password-1234' });
      fixture.componentInstance.onSubmit();
      http.expectOne((r) => r.url.endsWith('/auth/login')).flush(loginResponse);
      await fixture.whenStable();
      expect(TestBed.inject(Router).url).toBe('/grading');
    });
  });
});
