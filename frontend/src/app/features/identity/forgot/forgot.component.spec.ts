import { ComponentFixture, TestBed } from '@angular/core/testing';
import { By } from '@angular/platform-browser';
import { provideRouter } from '@angular/router';
import { of, throwError } from 'rxjs';
import { vi } from 'vitest';

import { IdentityService } from '../identity.service';
import { PublicContext } from '../identity.types';
import { ForgotComponent } from './forgot.component';

const context: PublicContext = {
  initialized: true,
  smtp_configured: false,
  school_name: null,
  logo_etag: null,
  logo_url: null,
  setup_available: false,
};

describe('ForgotComponent — recuperación LAN', () => {
  const api = {
    publicContext: () => of({ ...context, smtp_configured: smtp }),
    forgot: vi.fn(() => of(undefined)),
  };

  let smtp: boolean;

  beforeEach(async () => {
    vi.clearAllMocks();
    smtp = false;
    await TestBed.configureTestingModule({
      imports: [ForgotComponent],
      providers: [
        provideRouter([]),
        { provide: IdentityService, useValue: api },
      ],
    }).compileComponents();
  });

  function render(): ComponentFixture<ForgotComponent> {
    const fixture = TestBed.createComponent(ForgotComponent);
    fixture.detectChanges();
    return fixture;
  }

  it('muestra el aviso presencial y no el formulario sin SMTP', () => {
    const fixture = render();
    expect(fixture.nativeElement.textContent).toContain('Recuperación presencial');
    expect(fixture.nativeElement.textContent).toContain('Acércate a Dirección o Secretaría');
    expect(fixture.debugElement.query(By.css('form'))).toBeFalsy();
  });

  it('muestra el formulario de correo cuando SMTP está configurado', () => {
    smtp = true;
    const fixture = render();
    expect(fixture.debugElement.query(By.css('#forgot-email'))).toBeTruthy();
    expect(fixture.nativeElement.textContent).toContain('vigencia de 30 minutos');
  });

  it('envía el correo y muestra la confirmación genérica', () => {
    smtp = true;
    const fixture = render();
    fixture.componentInstance.form.setValue({ email: 'ada@example.com' });
    fixture.componentInstance.onSubmit();
    expect(api.forgot).toHaveBeenCalledWith({ email: 'ada@example.com' });
    fixture.detectChanges();
    expect(fixture.nativeElement.textContent).toContain('Si el correo está registrado');
  });

  it('muestra el mensaje LAN cuando status=0', () => {
    smtp = true;
    api.forgot = vi.fn(() => throwError(() => ({ status: 0, error: 'unknown_error', message: 'Network Error' })));
    const fixture = render();
    fixture.componentInstance.form.setValue({ email: 'ada@example.com' });
    fixture.componentInstance.onSubmit();
    fixture.detectChanges();
    expect(fixture.nativeElement.textContent).toContain('No se pudo conectar con el servidor del colegio');
  });
});
