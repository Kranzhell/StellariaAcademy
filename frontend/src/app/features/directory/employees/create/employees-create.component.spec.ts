import { ComponentFixture, TestBed } from '@angular/core/testing';
import { By } from '@angular/platform-browser';
import { Location } from '@angular/common';
import { provideRouter, Router } from '@angular/router';
import { of } from 'rxjs';
import { beforeEach, describe, expect, it, vi } from 'vitest';

import { Permission } from '@core/auth/permissions';
import { SessionService } from '@core/session/session.service';
import { DirectoryService } from '@features/directory/directory.service';
import { ToastService } from '@shared/toast/toast.service';
import { EmployeesCreateComponent } from './employees-create.component';

describe('EmployeesCreateComponent — alta atómica', () => {
  let fixture: ComponentFixture<EmployeesCreateComponent>;
  let createEmployeeFull: ReturnType<typeof vi.fn<(input: unknown) => unknown>>;
  let granted: ReadonlySet<Permission>;

  beforeEach(async () => {
    if (!HTMLDialogElement.prototype.showModal) {
      HTMLDialogElement.prototype.showModal = function (): void {
        this.setAttribute('open', '');
      };
    }
    if (!HTMLDialogElement.prototype.close) {
      HTMLDialogElement.prototype.close = function (): void {
        this.removeAttribute('open');
      };
    }
    granted = new Set([Permission.EmployeeManage, Permission.EmployeeRead, Permission.UserManage]);
    createEmployeeFull = vi.fn(() =>
      of({
        employee: {
          id: 'emp-new',
          person_id: 'person-new',
          employee_type: 'teacher',
          person: { first_names: 'Luisa', last_names: 'Gómez' },
        },
        user: { user_id: 'user-new', username: 'luisa.gomez' },
        temporary_password: 'Stellaria4829',
      }),
    );
    await TestBed.configureTestingModule({
      imports: [EmployeesCreateComponent],
      providers: [
        provideRouter([{ path: '**', children: [] }]),
        {
          provide: DirectoryService,
          useValue: {
            searchPeople: () => of({ items: [] }),
            createEmployeeFull: (input: unknown) => createEmployeeFull(input),
          },
        },
        { provide: SessionService, useValue: { can: (p: Permission) => granted.has(p) } },
        { provide: ToastService, useValue: { success: vi.fn() } },
        { provide: Location, useValue: { back: vi.fn() } },
      ],
    }).compileComponents();
    fixture = TestBed.createComponent(EmployeesCreateComponent);
    fixture.detectChanges();
  });

  function component(): any {
    return fixture.componentInstance as any;
  }

  function fillPerson(): void {
    component().personForm.patchValue({ first_names: 'Luisa', last_names: 'Gómez' });
  }

  it('muestra el switch de acceso solo con UserManage', () => {
    expect(fixture.nativeElement.textContent).toContain('Crear cuenta de acceso ahora');
    granted = new Set([Permission.EmployeeManage]);
    fixture = TestBed.createComponent(EmployeesCreateComponent);
    fixture.detectChanges();
    expect(fixture.nativeElement.textContent).not.toContain('Crear cuenta de acceso ahora');
  });

  it('la especialidad aparece solo para docentes', () => {
    expect(fixture.nativeElement.textContent).toContain('Especialidad');
    component().personForm.controls.employee_type.setValue('administrative');
    fixture.detectChanges();
    expect(fixture.nativeElement.textContent).not.toContain('Especialidad');
  });

  it('el switch de acceso propone usuario y correo desde los datos personales', () => {
    component().personForm.patchValue({
      first_names: 'Luisa',
      last_names: 'Gómez',
      email: 'luisa@escuela.local',
    });
    component().toggleAccount();
    fixture.detectChanges();
    expect(component().accountForm.controls.username.value).toBe('luisa.gomez');
    expect(component().accountForm.controls.email.value).toBe('luisa@escuela.local');
  });

  it('no envía si el alias de la cuenta es inválido', () => {
    fillPerson();
    component().toggleAccount();
    component().accountForm.patchValue({
      username: '1-invalido',
      email: 'luisa@escuela.local',
    });
    component().submit();
    expect(createEmployeeFull).not.toHaveBeenCalled();
  });

  it('envía el payload atómico con la cuenta y ofrece el CTA de asignación', () => {
    fillPerson();
    component().toggleAccount();
    component().accountForm.patchValue({
      username: 'luisa.gomez',
      email: 'luisa@escuela.local',
    });
    component().submit();
    expect(createEmployeeFull).toHaveBeenCalledWith(
      expect.objectContaining({
        account: { username: 'luisa.gomez', email: 'luisa@escuela.local' },
        employee: expect.objectContaining({ employee_type: 'teacher' }),
      }),
    );
    fixture.detectChanges();
    expect(fixture.nativeElement.textContent).toContain('Empleado registrado');
    const cta = fixture.debugElement.query(By.css('[data-testid="assign-courses"]'));
    expect(cta).toBeTruthy();
  });

  it('muestra la clave temporal sin navegar y solo va a la ficha al pulsar el CTA', () => {
    const navigate = vi.spyOn(TestBed.inject(Router), 'navigate').mockResolvedValue(true);
    fillPerson();
    component().toggleAccount();
    component().accountForm.patchValue({
      username: 'luisa.gomez',
      email: 'luisa@escuela.local',
    });
    component().submit();
    fixture.detectChanges();

    expect(fixture.nativeElement.textContent).toContain('Stellaria4829');
    expect(fixture.debugElement.query(By.css('[data-testid="copy-password"]'))).toBeTruthy();
    expect(navigate).not.toHaveBeenCalled();

    fixture.debugElement
      .query(By.css('[data-testid="temporary-password-done"]'))
      .nativeElement.click();
    fixture.detectChanges();
    expect(navigate).not.toHaveBeenCalled();
    expect(fixture.debugElement.query(By.css('[data-testid="view-employee"]'))).toBeTruthy();

    fixture.debugElement.query(By.css('[data-testid="view-employee"]')).nativeElement.click();
    expect(navigate).toHaveBeenCalledWith(['/directory/employees', 'emp-new']);
  });
});
