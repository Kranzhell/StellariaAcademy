import { ComponentFixture, TestBed } from '@angular/core/testing';
import { Location } from '@angular/common';
import { provideRouter, Router } from '@angular/router';
import { By } from '@angular/platform-browser';
import { of, throwError } from 'rxjs';
import { beforeEach, describe, expect, it, vi } from 'vitest';

import { Permission } from '@core/auth/permissions';
import { SessionService } from '@core/session/session.service';
import { AcademicCalendarService } from '@features/academic-calendar/academic-calendar.service';
import { DirectoryService } from '@features/directory/directory.service';
import { EnrollmentService } from '@features/enrollment/enrollment.service';
import { ToastService } from '@shared/toast/toast.service';
import { StudentsCreateComponent } from './students-create.component';

const CREATED = {
  student: { id: 'stu-new', person_id: 'person-new' },
  guardians: [],
  enrollment: null,
};

describe('StudentsCreateComponent — alta atómica', () => {
  let fixture: ComponentFixture<StudentsCreateComponent>;
  let createStudentFull: ReturnType<typeof vi.fn<(input: unknown) => unknown>>;
  let granted: ReadonlySet<Permission>;

  beforeEach(async () => {
    granted = new Set([
      Permission.StudentManage,
      Permission.GuardianManage,
      Permission.GuardianRead,
      Permission.EnrollmentManage,
      Permission.EnrollmentRead,
    ]);
    createStudentFull = vi.fn(() => of(CREATED));
    await TestBed.configureTestingModule({
      imports: [StudentsCreateComponent],
      providers: [
        provideRouter([{ path: '**', children: [] }]),
        {
          provide: DirectoryService,
          useValue: {
            searchPeople: () => of({ items: [] }),
            createStudentFull: (input: unknown) => createStudentFull(input),
          },
        },
        {
          provide: AcademicCalendarService,
          useValue: {
            listSchoolYears: () => of({ items: [{ id: 'year-1', name: '2026-2027' }], page: 1, page_size: 1, total_pages: 1, total_items: 1 }),
          },
        },
        {
          provide: EnrollmentService,
          useValue: {
            listCourses: () => of({ items: [
              { id: 'course-1', section: 'U', max_capacity: 30, enrolled_count: 24, academic_level: { name: '4.º Grado' } },
            ], page: 1, page_size: 100, total_pages: 1, total_items: 1 }),
          },
        },
        { provide: SessionService, useValue: { can: (p: Permission) => granted.has(p) } },
        { provide: ToastService, useValue: { success: vi.fn() } },
        { provide: Location, useValue: { back: vi.fn() } },
      ],
    }).compileComponents();
    fixture = TestBed.createComponent(StudentsCreateComponent);
    fixture.detectChanges();
  });

  function component(): any {
    return fixture.componentInstance as any;
  }

  function fillStudent(): void {
    component().studentForm.patchValue({ first_names: 'María', last_names: 'López' });
  }

  it('muestra el stepper de 3 pasos y el documento es opcional', () => {
    expect(fixture.nativeElement.textContent).toContain('1. Estudiante');
    expect(fixture.nativeElement.textContent).toContain('2. Representantes');
    expect(fixture.nativeElement.textContent).toContain('3. Matrícula y Resumen');
    expect(fixture.nativeElement.textContent).toContain('(opcional)');
  });

  it('envía el payload atómico sin cédula y sin matrícula', () => {
    fillStudent();
    component().submit();
    expect(createStudentFull).toHaveBeenCalledWith({
      student: {
        person: {
          first_names: 'María',
          last_names: 'López',
          document_type: undefined,
          document_number: undefined,
          birth_date: undefined,
          gender: 'unspecified',
          address: undefined,
          phone: undefined,
          email: undefined,
        },
        admission_date: undefined,
      },
      guardians: [],
      enrollment: null,
    });
  });

  it('reutiliza una persona existente: fija person_id y rellena el formulario', () => {
    component().reuseStudent({
      id: 'person-42',
      first_names: 'Ana',
      last_names: 'Pérez',
      document_type: 'V',
      document_number: '14820310',
      birth_date: null,
      gender: 'female',
      address: null,
      phone: null,
      email: 'ana@example.com',
      profiles: { employee: null, student: null, guardian: null },
      linked_students_count: 0,
    });
    fixture.detectChanges();
    expect(component().personId()).toBe('person-42');
    expect(fixture.nativeElement.textContent).toContain('Datos reutilizados');
    expect(fixture.nativeElement.textContent).toContain('Editar datos');
  });

  it('un 409 de cédula de representante vuelve al Paso 2 sin perder los datos', () => {
    fillStudent();
    component().addGuardian();
    component().guardians()[0].form.patchValue({
      first_names: 'Juan',
      last_names: 'Pérez',
      document_number: '12345678',
    });
    createStudentFull.mockReturnValueOnce(
      throwError(() => ({ status: 409, error: 'guardian_document_taken', message: 'Cédula duplicada' })),
    );
    component().submit();
    fixture.detectChanges();
    expect(component().currentStep()).toBe(1);
    expect(fixture.nativeElement.textContent).toContain('Revisa el Paso 2');
    expect(component().studentForm.controls.first_names.value).toBe('María');
    expect(component().guardians()[0].form.get('first_names')?.value).toBe('Juan');
  });

  it('oculta el bloque de representantes y la matrícula sin permisos', () => {
    granted = new Set([Permission.StudentManage, Permission.StudentRead]);
    component().goTo(1);
    fixture.detectChanges();
    expect(fixture.nativeElement.textContent).toContain('No tienes permiso para vincular representantes');
    component().goTo(2);
    fixture.detectChanges();
    expect(fixture.nativeElement.textContent).toContain('No tienes permiso para matricular');
  });

  it('muestra los cupos del curso en el Paso 3', () => {
    component().setEnrollEnabled(true);
    component().goTo(2);
    fixture.detectChanges();
    expect(fixture.nativeElement.textContent).toContain('24/30 cupos');
  });

  it('abre el alta nueva desde el buscador con la cédula precargada', () => {
    component().goTo(1);
    component().guardianLookupDocument.set({ document_type: 'V', document_number: '12345678' });
    fixture.detectChanges();

    const lookup = fixture.debugElement.query(By.css('stl-person-lookup'));
    lookup.componentInstance.createNew.emit();
    fixture.detectChanges();

    const draft = component().guardians()[0];
    expect(component().guardians().length).toBe(1);
    expect(draft.kind).toBe('new');
    expect(draft.form.controls.document_type.value).toBe('V');
    expect(draft.form.controls.document_number.value).toBe('12345678');
  });

  it('vincula una persona existente en un clic sin campos de identidad editables', () => {
    component().goTo(1);
    fixture.detectChanges();
    component().reuseGuardian({
      id: 'person-42',
      first_names: 'Rosa',
      last_names: 'Nueva',
      document_type: 'V',
      document_number: '14820310',
      birth_date: null,
      gender: 'female',
      address: null,
      phone: null,
      email: null,
      profiles: { employee: null, student: null, guardian: null },
      linked_students_count: 0,
    });
    fixture.detectChanges();

    expect(component().guardians()[0].kind).toBe('existing');
    expect(fixture.nativeElement.textContent).toContain('ya registrado');
    expect(fixture.debugElement.query(By.css('[id^="guardian-first-"]'))).toBeNull();

    fillStudent();
    component().submit();
    const payload = createStudentFull.mock.calls[0][0] as any;
    expect(payload.guardians).toEqual([
      {
        person_id: 'person-42',
        occupation: undefined,
        relationship: 'tutor',
        is_primary: true,
        can_pick_up: false,
        receives_notifications: true,
      },
    ]);
  });

  it('envía teléfono y correo del representante nuevo dentro de person', () => {
    fillStudent();
    component().addGuardian();
    component().guardians()[0].form.patchValue({
      first_names: 'Juan',
      last_names: 'Pérez',
      document_number: '12345678',
      phone: '0424-1234567',
      email: 'juan@example.com',
    });
    component().submit();

    const payload = createStudentFull.mock.calls[0][0] as any;
    expect(payload.guardians[0].person).toMatchObject({
      first_names: 'Juan',
      last_names: 'Pérez',
      document_type: 'V',
      document_number: '12345678',
      phone: '0424-1234567',
      email: 'juan@example.com',
    });
  });

  it('muestra un resumen de inscripción con representantes y curso elegido', () => {
    fillStudent();
    component().addGuardian();
    component().guardians()[0].form.patchValue({
      first_names: 'Juan',
      last_names: 'Pérez',
      document_number: '12345678',
      relationship: 'father',
    });
    component().setEnrollEnabled(true);
    component().selectedCourseId.set('course-1');
    component().goTo(2);
    fixture.detectChanges();

    const text = fixture.nativeElement.textContent;
    expect(text).toContain('Resumen de inscripción');
    expect(text).not.toContain('Resumen atómico');
    expect(text).toContain('El estudiante, sus representantes y la matrícula');
    expect(text).toContain('Juan Pérez');
    expect(text).toContain('Padre');
    expect(text).toContain('4.º Grado «U» · 24/30 cupos');
    expect(text).toContain('2026-2027');
  });

  it('marca como touched y avisa si el representante nuevo no tiene cédula', () => {
    component().goTo(1);
    component().addGuardian();
    fixture.detectChanges();

    component().next();
    fixture.detectChanges();

    expect(component().currentStep()).toBe(1);
    expect(component().guardians()[0].form.controls.document_number.touched).toBe(true);
    expect(fixture.nativeElement.textContent).toContain('Completa nombres, apellidos y cédula');

    fillStudent();
    component().submit();
    expect(createStudentFull).not.toHaveBeenCalled();
  });
});
