import { ComponentFixture, TestBed } from '@angular/core/testing';
import { provideHttpClient, withInterceptors } from '@angular/common/http';
import { HttpTestingController, provideHttpClientTesting } from '@angular/common/http/testing';
import { provideRouter, Router, withComponentInputBinding } from '@angular/router';
import { By } from '@angular/platform-browser';
import { vi } from 'vitest';

import { baseUrlInterceptor } from '@core/http/base-url.interceptor';
import { errorInterceptor } from '@core/http/error.interceptor';
import { Role } from '@core/auth/permissions';
import { PendingRedirectService } from '@core/auth/pending-redirect.service';
import { SessionService } from '@core/session/session.service';
import { LoginResponse } from '../identity.types';

import { LoginComponent } from './login.component';

const loginResponse: LoginResponse = {
  token: 'jwt-fake',
  username: 'ada.lovelace',
  expires_at: '2026-07-06T12:00:00Z',
  user_id: '00000000-0000-0000-0000-000000000001',
  employee_id: '00000000-0000-0000-0000-000000000002',
  email: 'ada@example.com',
  role: Role.Director,
};

describe('LoginComponent — Split Panel (Iteración 20)', () => {
  let fixture: ComponentFixture<LoginComponent>;
  let http: HttpTestingController;
  const mockSession = {
    isLoggedIn: vi.fn<() => boolean>(() => false),
    start: vi.fn(),
  };

  beforeEach(async () => {
    vi.clearAllMocks();
    await TestBed.configureTestingModule({
      imports: [LoginComponent],
      providers: [
        provideHttpClient(withInterceptors([baseUrlInterceptor, errorInterceptor])),
        provideHttpClientTesting(),
        provideRouter(
          [
            { path: 'dashboard', children: [] },
            { path: 'grading', children: [] },
          ],
          withComponentInputBinding(),
        ),
        { provide: SessionService, useValue: mockSession },
      ],
    }).compileComponents();

    http = TestBed.inject(HttpTestingController);
    fixture = TestBed.createComponent(LoginComponent);
    fixture.detectChanges();
  });

  afterEach(() => {
    http.verify();
  });

  describe('render — Split Panel structure (Iter 20)', () => {
    it('renders the brand panel and the form panel as siblings', () => {
      const brandPanel = fixture.debugElement.query(By.css('.login__brand'));
      const formPanel = fixture.debugElement.query(By.css('.login__form'));
      expect(brandPanel).toBeTruthy();
      expect(formPanel).toBeTruthy();
    });

    it('renders the identifier and password inputs inside the form panel', () => {
      const text = fixture.nativeElement.textContent;
      expect(text).toContain('Correo o usuario');
      expect(text).toContain('Contraseña');
      expect(text).toContain('Iniciar sesión');
    });

    it('renders the constellation-backdrop shared atom in the brand panel', () => {
      const brandPanel = fixture.debugElement.query(By.css('.login__brand'));
      const backdrop = brandPanel.query(By.css('stl-constellation-backdrop'));
      expect(backdrop).toBeTruthy();
    });

    it('renders the "Configurar el sistema por primera vez" link to /identity/setup', () => {
      const linkByText = fixture.debugElement.queryAll(By.css('a'))
        .find((a) => a.nativeElement.textContent?.includes('Configurar el sistema por primera vez'));
      expect(linkByText).toBeTruthy();
      expect(linkByText!.nativeElement.getAttribute('href')).toBe('/identity/setup');
    });

    it('renders the "¿Olvidaste tu contraseña?" link to /identity/forgot', () => {
      const linkByText = fixture.debugElement.queryAll(By.css('a'))
        .find((a) => a.nativeElement.textContent?.includes('¿Olvidaste tu contraseña?'));
      expect(linkByText).toBeTruthy();
      expect(linkByText!.nativeElement.getAttribute('href')).toBe('/identity/forgot');
    });

    it('does not place the wordmark inside the form panel card (moved to brand panel)', () => {
      const formPanel = fixture.debugElement.query(By.css('.login__form'));
      const wordmarkInsideForm = formPanel.query(By.css('stl-wordmark'));
      expect(wordmarkInsideForm).toBeFalsy();
    });
  });

  describe('validation', () => {
    it('marks identifier and password as touched when submitting an empty form', () => {
      const form = fixture.componentInstance.form;
      expect(form.controls.identifier.touched).toBe(false);

      fixture.componentInstance.onSubmit();
      fixture.detectChanges();

      expect(form.controls.identifier.touched).toBe(true);
      expect(form.controls.password.touched).toBe(true);

      const text = fixture.nativeElement.textContent;
      expect(text).toContain('El correo o usuario es obligatorio');
      expect(text).toContain('La contraseña es obligatoria');
    });

    it('keeps the submit button disabled while the form is invalid', () => {
      const submitBtn = fixture.debugElement.query(By.css('button[type="submit"]')).nativeElement as HTMLButtonElement;
      expect(submitBtn.disabled).toBe(true);
    });

    it('enables submit when identifier and password are filled', () => {
      fixture.componentInstance.form.patchValue({
        identifier: 'ada@example.com',
        password: 'a-very-long-password-1234',
      });
      fixture.detectChanges();

      const submitBtn = fixture.debugElement.query(By.css('button[type="submit"]')).nativeElement as HTMLButtonElement;
      expect(submitBtn.disabled).toBe(false);
    });
  });

  describe('submit happy path', () => {
    it('POSTs to /auth/login and starts the session on 200', () => {
      fixture.componentInstance.form.patchValue({
        identifier: 'ada@example.com',
        password: 'a-very-long-password-1234',
      });
      fixture.detectChanges();

      fixture.componentInstance.onSubmit();

      const req = http.expectOne((r) => r.url.endsWith('/auth/login'));
      expect(req.request.method).toBe('POST');
      expect(req.request.body).toEqual({
        identifier: 'ada@example.com',
        password: 'a-very-long-password-1234',
      });
      req.flush(loginResponse);

      expect(mockSession.start).toHaveBeenCalledWith(loginResponse);
    });

    it('clears loading and shows the localized error on 401 invalid_credentials', () => {
      fixture.componentInstance.form.patchValue({
        identifier: 'ada@example.com',
        password: 'wrong-password',
      });
      fixture.detectChanges();

      fixture.componentInstance.onSubmit();

      const req = http.expectOne((r) => r.url.endsWith('/auth/login'));
      req.flush(
        { error: 'invalid_credentials', description: 'Invalid email or password' },
        { status: 401, statusText: 'Unauthorized' },
      );

      expect(fixture.componentInstance.loading()).toBe(false);
      expect(fixture.componentInstance.errorMessage()).toBe(
        'Correo, usuario o contraseña incorrectos.',
      );

      fixture.detectChanges();
      const text = fixture.nativeElement.textContent;
      expect(text).toContain('Correo, usuario o contraseña incorrectos.');
    });
  });

  describe('destino tras login', () => {
    it('navigates to /dashboard after successful login when no destination is pending', async () => {
      const router = TestBed.inject(Router);

      fixture.componentInstance.form.patchValue({
        identifier: 'ada@example.com',
        password: 'a-very-long-password-1234',
      });
      fixture.detectChanges();

      fixture.componentInstance.onSubmit();

      const req = http.expectOne((r) => r.url.endsWith('/auth/login'));
      req.flush(loginResponse);
      await fixture.whenStable();

      expect(mockSession.start).toHaveBeenCalledWith(loginResponse);
      expect(router.url).toBe('/dashboard');
    });

    it('navigates to the pending destination after successful login', async () => {
      const router = TestBed.inject(Router);
      TestBed.inject(PendingRedirectService).remember('/grading');

      fixture.componentInstance.form.patchValue({
        identifier: 'ada@example.com',
        password: 'a-very-long-password-1234',
      });
      fixture.detectChanges();

      fixture.componentInstance.onSubmit();

      const req = http.expectOne((r) => r.url.endsWith('/auth/login'));
      req.flush(loginResponse);
      await fixture.whenStable();

      expect(router.url).toBe('/grading');
    });
  });
});
