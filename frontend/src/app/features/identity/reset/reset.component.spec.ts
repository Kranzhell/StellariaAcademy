import { ComponentFixture, TestBed } from '@angular/core/testing';
import { By } from '@angular/platform-browser';
import { ActivatedRoute, provideRouter } from '@angular/router';
import { of } from 'rxjs';
import { vi } from 'vitest';

import { IdentityService } from '../identity.service';
import { PublicContext } from '../identity.types';
import { ResetComponent } from './reset.component';

const context: PublicContext = {
  initialized: true,
  smtp_configured: false,
  school_name: null,
  logo_etag: null,
  logo_url: null,
  setup_available: false,
};

describe('ResetComponent — nueva contraseña', () => {
  const api = {
    publicContext: () => of({ ...context, smtp_configured: smtp }),
    reset: vi.fn(() => of(undefined)),
  };

  let smtp: boolean;
  let token: string;

  beforeEach(async () => {
    vi.clearAllMocks();
    smtp = false;
    token = 'reset-token-123';
    await TestBed.configureTestingModule({
      imports: [ResetComponent],
      providers: [
        provideRouter([{ path: 'identity/login', children: [] }]),
        { provide: ActivatedRoute, useValue: { snapshot: { queryParamMap: { get: (key: string) => (key === 'token' ? token : null) } } } },
        { provide: IdentityService, useValue: api },
      ],
    }).compileComponents();
  });

  function render(): ComponentFixture<ResetComponent> {
    const fixture = TestBed.createComponent(ResetComponent);
    fixture.detectChanges();
    return fixture;
  }

  it('muestra el aviso presencial cuando no hay SMTP', () => {
    const fixture = render();
    expect(fixture.nativeElement.textContent).toContain('Recuperación presencial');
    expect(fixture.debugElement.query(By.css('form'))).toBeFalsy();
  });

  it('muestra el error de enlace incompleto sin token', () => {
    smtp = true;
    token = '';
    const fixture = render();
    expect(fixture.debugElement.query(By.css('[data-testid="missing-token"]'))).toBeTruthy();
  });

  it('valida que las contraseñas coincidan', () => {
    smtp = true;
    const fixture = render();
    fixture.componentInstance.form.setValue({ password: 'password123', confirm: 'otra-cosa' });
    expect(fixture.componentInstance.form.controls.confirm.hasError('passwordMismatch')).toBe(true);
    fixture.componentInstance.onSubmit();
    expect(api.reset).not.toHaveBeenCalled();
  });

  it('envía el token y la nueva contraseña', () => {
    smtp = true;
    const fixture = render();
    fixture.componentInstance.form.setValue({ password: 'password123', confirm: 'password123' });
    fixture.componentInstance.onSubmit();
    expect(api.reset).toHaveBeenCalledWith({ token: 'reset-token-123', password: 'password123' });
  });
});
