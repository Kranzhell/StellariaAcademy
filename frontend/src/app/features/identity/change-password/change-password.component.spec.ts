import { ComponentFixture, TestBed } from '@angular/core/testing';
import { provideHttpClient, withInterceptors } from '@angular/common/http';
import { HttpTestingController, provideHttpClientTesting } from '@angular/common/http/testing';
import { provideRouter, Router } from '@angular/router';
import { By } from '@angular/platform-browser';
import { beforeEach, describe, expect, it, vi } from 'vitest';

import { baseUrlInterceptor } from '@core/http/base-url.interceptor';
import { errorInterceptor } from '@core/http/error.interceptor';
import { SessionService } from '@core/session/session.service';
import { environment } from '@env/environment';

import { ChangePasswordComponent } from './change-password.component';

describe('ChangePasswordComponent', () => {
  let fixture: ComponentFixture<ChangePasswordComponent>;
  let http: HttpTestingController;
  let session: SessionService;

  const startSession = (mustChange: boolean): void => {
    session.start({
      token: 'jwt-test',
      username: 'docente',
      expires_at: '2030-01-01T00:00:00Z',
      user_id: '00000000-0000-0000-0000-000000000001',
      employee_id: null,
      email: 'docente@example.com',
      role: 'teacher',
      must_change_password: mustChange,
    });
  };

  beforeEach(async () => {
    sessionStorage.clear();
    await TestBed.configureTestingModule({
      imports: [ChangePasswordComponent],
      providers: [
        provideHttpClient(withInterceptors([baseUrlInterceptor, errorInterceptor])),
        provideHttpClientTesting(),
        provideRouter([]),
      ],
    }).compileComponents();
    session = TestBed.inject(SessionService);
    startSession(true);
    http = TestBed.inject(HttpTestingController);
    fixture = TestBed.createComponent(ChangePasswordComponent);
    fixture.detectChanges();
  });

  function fill(current: string, next: string, confirm: string): void {
    const component = fixture.componentInstance as unknown as {
      form: { setValue(value: Record<string, string>): void };
    };
    component.form.setValue({
      currentPassword: current,
      newPassword: next,
      confirmPassword: confirm,
    });
    fixture.detectChanges();
  }

  it('mantiene la sesión y muestra error inline con una clave temporal incorrecta', () => {
    fill('Stellaria0000', 'clave-definitiva-123', 'clave-definitiva-123');
    fixture.debugElement
      .query(By.css('[data-testid="submit-password"]'))
      .nativeElement.click();
    fixture.detectChanges();

    const req = http.expectOne(`${environment.apiBaseUrl}/auth/change-password`);
    expect(req.request.body).toEqual({
      current_password: 'Stellaria0000',
      new_password: 'clave-definitiva-123',
    });
    // 400, nunca 401: el interceptor no debe cerrar la sesión.
    req.flush(
      { error: 'invalid_current_password', description: 'Current password is incorrect' },
      { status: 400, statusText: 'Bad Request' },
    );
    fixture.detectChanges();

    expect(fixture.nativeElement.textContent).toContain('contraseña temporal no coincide');
    expect(session.isLoggedIn()).toBe(true);
    expect(session.mustChangePassword()).toBe(true);
  });

  it('limpia el flag y entra al panel con el mismo JWT al guardar', () => {
    const navigate = vi.spyOn(TestBed.inject(Router), 'navigateByUrl').mockResolvedValue(true);
    fill('Stellaria4829', 'clave-definitiva-123', 'clave-definitiva-123');
    fixture.debugElement
      .query(By.css('[data-testid="submit-password"]'))
      .nativeElement.click();
    http.expectOne(`${environment.apiBaseUrl}/auth/change-password`).flush({});
    fixture.detectChanges();

    expect(session.mustChangePassword()).toBe(false);
    expect(session.isLoggedIn()).toBe(true);
    expect(navigate).toHaveBeenCalledWith('/dashboard', { replaceUrl: true });
  });

  it('cierra la sesión desde la cabecera mínima', () => {
    const navigate = vi.spyOn(TestBed.inject(Router), 'navigateByUrl').mockResolvedValue(true);
    fixture.debugElement.query(By.css('[data-testid="logout"]')).nativeElement.click();

    expect(session.isLoggedIn()).toBe(false);
    expect(navigate).toHaveBeenCalledWith('/identity/login', { replaceUrl: true });
  });

  it('valida longitud y coincidencia antes de enviar nada', () => {
    fill('Stellaria4829', 'corta', 'otra');
    fixture.debugElement
      .query(By.css('[data-testid="submit-password"]'))
      .nativeElement.click();
    fixture.detectChanges();

    http.expectNone(`${environment.apiBaseUrl}/auth/change-password`);
    expect(fixture.nativeElement.textContent).toContain('8 caracteres');
  });
});
