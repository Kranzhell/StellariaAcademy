import { ComponentFixture, TestBed } from '@angular/core/testing';
import { By } from '@angular/platform-browser';
import { provideRouter, Router, withComponentInputBinding } from '@angular/router';
import { provideHttpClient, withInterceptors } from '@angular/common/http';
import { provideHttpClientTesting } from '@angular/common/http/testing';
import { of, throwError } from 'rxjs';
import { vi } from 'vitest';

import { errorInterceptor } from '@core/http/error.interceptor';
import { baseUrlInterceptor } from '@core/http/base-url.interceptor';
import { SessionService } from '@core/session/session.service';
import { IdentityService } from '../identity.service';
import { PublicContext } from '../identity.types';
import { SetupComponent } from './setup.component';

const context: PublicContext = {
  initialized: false,
  smtp_configured: false,
  school_name: null,
  logo_etag: null,
  logo_url: null,
  setup_available: true,
};

describe('SetupComponent — alta única del Director', () => {
  let fixture: ComponentFixture<SetupComponent>;
  let component: SetupComponent;
  let identity: { bootstrap: ReturnType<typeof vi.fn>; publicContext: ReturnType<typeof vi.fn> };
  let setupAvailable: boolean;
  const mockSession = { isLoggedIn: vi.fn<() => boolean>(() => false), start: vi.fn() };

  beforeEach(async () => {
    vi.clearAllMocks();
    setupAvailable = true;
    identity = {
      bootstrap: vi.fn(() => of({})),
      publicContext: vi.fn(() => of({ ...context, setup_available: setupAvailable } as PublicContext)),
    };

    await TestBed.configureTestingModule({
      imports: [SetupComponent],
      providers: [
        provideHttpClient(withInterceptors([baseUrlInterceptor, errorInterceptor])),
        provideHttpClientTesting(),
        provideRouter([{ path: '**', children: [] }], withComponentInputBinding()),
        { provide: IdentityService, useValue: identity },
        { provide: SessionService, useValue: mockSession },
      ],
    }).compileComponents();

    vi.spyOn(TestBed.inject(Router), 'navigate').mockResolvedValue(true);
    fixture = TestBed.createComponent(SetupComponent);
    component = fixture.componentInstance;
    fixture.detectChanges();
  });

  function getSubmitButton(): HTMLButtonElement {
    return fixture.debugElement.query(By.css('button[type="submit"]')).nativeElement as HTMLButtonElement;
  }

  it('renderiza dos secciones, documento, correo y las dos contraseñas', () => {
    expect(fixture.nativeElement.textContent).toContain('1. Datos del Director');
    expect(fixture.nativeElement.textContent).toContain('2. Credenciales de acceso');
    for (const id of ['setup-first-names', 'setup-last-names', 'setup-username', 'setup-email', 'setup-document-type', 'setup-document-number', 'setup-password', 'setup-confirm']) {
      expect(fixture.debugElement.query(By.css(`#${id}`))).toBeTruthy();
    }
  });

  it('mantiene el botón habilitado con el formulario vacío (solo loading deshabilita)', () => {
    expect(getSubmitButton().disabled).toBe(false);
  });

  it('rechaza contraseñas que no coinciden', () => {
    component.form.patchValue({
      first_names: 'María', last_names: 'López', username: 'maria.lopez',
      email: 'maria@escuela.local', password: 'password123', confirm: 'otra-cosa',
    });
    expect(component.form.controls.confirm.hasError('passwordMismatch')).toBe(true);
    component.onSubmit();
    fixture.detectChanges();
    expect(fixture.nativeElement.textContent).toContain('Las contraseñas no coinciden');
    expect(identity.bootstrap).not.toHaveBeenCalled();
  });

  it('acepta contraseñas coincidentes', () => {
    component.form.patchValue({
      first_names: 'María', last_names: 'López', username: 'maria.lopez',
      email: 'maria@escuela.local', password: 'password123', confirm: 'password123',
    });
    expect(component.form.valid).toBe(true);
  });

  it('envía el payload canónico a bootstrap', () => {
    component.form.patchValue({
      first_names: 'María', last_names: 'López', username: 'maria.lopez',
      email: 'maria@escuela.local', password: 'password123', confirm: 'password123',
    });
    component.onSubmit();
    expect(identity.bootstrap).toHaveBeenCalledWith({
      first_names: 'María', last_names: 'López', username: 'maria.lopez',
      email: 'maria@escuela.local', password: 'password123',
      document_type: undefined, document_number: undefined,
    });
  });

  it('normaliza el par documento V / número', () => {
    component.form.patchValue({
      first_names: 'María', last_names: 'López', username: 'maria.lopez',
      email: 'maria@escuela.local', password: 'password123', confirm: 'password123',
      document_type: 'V', document_number: ' 11.234.567 ',
    });
    component.onSubmit();
    expect(identity.bootstrap).toHaveBeenCalledWith(expect.objectContaining({
      document_type: 'V', document_number: '11.234.567',
    }));
  });

  it('muestra el mensaje localizado de bootstrap_done', () => {
    identity.bootstrap.mockReturnValueOnce(
      throwError(() => ({ status: 409, error: 'bootstrap_done', message: 'done' })),
    );
    component.form.patchValue({
      first_names: 'María', last_names: 'López', username: 'maria.lopez',
      email: 'maria@escuela.local', password: 'password123', confirm: 'password123',
    });
    component.onSubmit();
    fixture.detectChanges();
    expect(fixture.nativeElement.textContent).toContain('El sistema ya fue inicializado');
  });

  it('muestra el aviso de alta desactivada', () => {
    identity.bootstrap.mockReturnValueOnce(
      throwError(() => ({ status: 403, error: 'bootstrap_disabled', message: 'disabled' })),
    );
    component.form.patchValue({
      first_names: 'María', last_names: 'López', username: 'maria.lopez',
      email: 'maria@escuela.local', password: 'password123', confirm: 'password123',
    });
    component.onSubmit();
    fixture.detectChanges();
    expect(fixture.nativeElement.textContent).toContain('desactivada por la administración');
  });

  it('no muestra el formulario cuando setup_available=false', () => {
    setupAvailable = false;
    identity.publicContext.mockReturnValue(of({ ...context, setup_available: false }));
    vi.spyOn(TestBed.inject(Router), 'navigate').mockResolvedValue(true);
    fixture = TestBed.createComponent(SetupComponent);
    fixture.detectChanges();
    expect(fixture.nativeElement.textContent).toContain('El sistema ya está configurado');
    expect(fixture.debugElement.query(By.css('form'))).toBeFalsy();
  });
});
