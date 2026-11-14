import { ComponentFixture, TestBed } from '@angular/core/testing';
import { ReactiveFormsModule } from '@angular/forms';
import { By } from '@angular/platform-browser';
import { provideRouter, withComponentInputBinding } from '@angular/router';
import { of, throwError } from 'rxjs';
import { provideHttpClient, withInterceptors } from '@angular/common/http';
import { provideHttpClientTesting } from '@angular/common/http/testing';
import { vi } from 'vitest';

import { errorInterceptor } from '@core/http/error.interceptor';
import { baseUrlInterceptor } from '@core/http/base-url.interceptor';
import { SessionService } from '@core/session/session.service';
import { IdentityService } from '../identity.service';
import { SetupComponent } from './setup.component';

describe('SetupComponent — formulario único de bootstrap', () => {
  let fixture: ComponentFixture<SetupComponent>;
  let component: SetupComponent;
  let identity: { bootstrap: ReturnType<typeof vi.fn> };

  const mockSession = { isLoggedIn: vi.fn<() => boolean>(() => false), start: vi.fn() };

  beforeEach(async () => {
    identity = { bootstrap: vi.fn(() => of({})) };

    await TestBed.configureTestingModule({
      imports: [ReactiveFormsModule, SetupComponent],
      providers: [
        provideHttpClient(withInterceptors([baseUrlInterceptor, errorInterceptor])),
        provideHttpClientTesting(),
        provideRouter(
          [{ path: 'identity/login', children: [] }],
          withComponentInputBinding(),
        ),
        { provide: IdentityService, useValue: identity },
        { provide: SessionService, useValue: mockSession },
      ],
    }).compileComponents();

    fixture = TestBed.createComponent(SetupComponent);
    component = fixture.componentInstance;
    fixture.detectChanges();
  });

  function getSubmitButton(): HTMLButtonElement {
    return fixture.debugElement.query(By.css('button[type="submit"]'))
      .nativeElement as HTMLButtonElement;
  }

  it('renders username, email and password fields', () => {
    expect(fixture.debugElement.query(By.css('#setup-username'))).toBeTruthy();
    expect(fixture.debugElement.query(By.css('#setup-email'))).toBeTruthy();
    expect(fixture.debugElement.query(By.css('#setup-password'))).toBeTruthy();
  });

  it('does not render the old wizard stepper or token field', () => {
    expect(fixture.nativeElement.textContent).not.toContain('Identidad');
    expect(fixture.nativeElement.textContent).not.toContain('Token de configuración');
    expect(fixture.debugElement.query(By.css('#setup-token'))).toBeFalsy();
  });

  it('keeps submit disabled while the form is invalid', () => {
    expect(getSubmitButton().disabled).toBe(true);
  });

  it('enables submit when username, email and password are valid', () => {
    component.form.patchValue({
      username: 'ada.lovelace',
      email: 'ada@example.com',
      password: 'securepass123',
    });
    fixture.detectChanges();

    expect(getSubmitButton().disabled).toBe(false);
  });

  it('rejects usernames outside the canonical rule', () => {
    component.form.patchValue({
      username: 'ada lovelace',
      email: 'ada@example.com',
      password: 'securepass123',
    });
    fixture.detectChanges();

    expect(component.form.controls.username.hasError('usernameCharset')).toBe(true);
    expect(getSubmitButton().disabled).toBe(true);
  });

  it('submits {username,email,password} through IdentityService.bootstrap', () => {
    component.form.patchValue({
      username: '  Ada.Lovelace  ',
      email: 'ada@example.com',
      password: 'securepass123',
    });
    fixture.detectChanges();

    component.onSubmit();

    expect(identity.bootstrap).toHaveBeenCalledWith({
      username: 'ada.lovelace',
      email: 'ada@example.com',
      password: 'securepass123',
    });
  });

  it('shows a localized message on 409 bootstrap_done', () => {
    identity.bootstrap.mockReturnValue(
      throwError(() => ({ status: 409, error: 'bootstrap_done', message: 'Bootstrap has already been completed' })),
    );
    component.form.patchValue({
      username: 'ada.lovelace',
      email: 'ada@example.com',
      password: 'securepass123',
    });
    fixture.detectChanges();

    component.onSubmit();
    fixture.detectChanges();

    expect(component.errorMessage()).toContain('ya fue inicializado');
  });

  it('maps validation_error to the backend description', () => {
    identity.bootstrap.mockReturnValue(
      throwError(() => ({
        status: 400,
        error: 'validation_error',
        message: 'Password must be at least 8 characters long',
      })),
    );
    component.form.patchValue({
      username: 'ada.lovelace',
      email: 'ada@example.com',
      password: 'securepass123',
    });
    fixture.detectChanges();

    component.onSubmit();
    fixture.detectChanges();

    expect(component.errorMessage()).toBe('Password must be at least 8 characters long');
  });
});
