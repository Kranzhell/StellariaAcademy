import { Component } from '@angular/core';
import { ComponentFixture, TestBed } from '@angular/core/testing';
import { ActivatedRoute, convertToParamMap, provideRouter } from '@angular/router';
import { FormControl, FormGroup } from '@angular/forms';
import { of, throwError } from 'rxjs';
import { beforeEach, describe, expect, it, vi } from 'vitest';

import { Role } from '@core/auth/permissions';
import { SessionService } from '@core/session/session.service';
import { AcademicCalendarService } from '@features/academic-calendar/academic-calendar.service';
import {
  AcademicLevelResponse,
  SchoolYearResponse,
} from '@features/academic-calendar/academic-calendar.types';
import { EnrollmentService } from '../../enrollment.service';
import {
  CourseResponse,
  EnrollmentResponse,
  EnrollmentStatus,
  Page,
} from '../../enrollment.types';
import { EnrollmentsListComponent } from './enrollments-list.component';
import { MiCursoComponent } from '../teacher/mi-curso.component';

@Component({ selector: 'stl-mi-curso', template: '<p>Mi curso</p>' })
class MiCursoStubComponent {}

const activeYear: SchoolYearResponse = {
  id: 'year-active',
  code: '2026-2027',
  name: 'Año Escolar 2026-2027',
  start_date: '2026-09-01',
  end_date: '2027-07-31',
  status: 'active',
  term_count: 3,
  open_terms: 3,
};
const closedYear: SchoolYearResponse = {
  ...activeYear,
  id: 'year-closed',
  code: '2025-2026',
  name: 'Año Escolar 2025-2026',
  status: 'closed',
};

const level = (id: string, number: number, name: string): AcademicLevelResponse => ({
  id,
  level_number: number,
  name,
  stage: 'preschool',
  grading_regime: 'descriptive',
  stage_order: 1,
  is_active: true,
});

function course(
  id: string,
  section: string,
  levelId: string,
  levelNumber = 3,
  levelName = '3.er Nivel',
): CourseResponse {
  return {
    id,
    school_year_id: activeYear.id,
    academic_level_id: levelId,
    section,
    homeroom_teacher_id: null,
    max_capacity: 30,
    enrolled_count: 0,
    grading_regime: 'descriptive',
    school_year: activeYear,
    academic_level: level(levelId, levelNumber, levelName),
    homeroom_teacher: null,
  };
}

const enrollmentRow: EnrollmentResponse = {
  id: 'e1',
  student_id: 's1',
  school_year_id: activeYear.id,
  course_id: 'course-a',
  status: 'active',
  enrollment_date: '2026-09-01',
  withdrawal_date: null,
  student: {
    id: 's1',
    student_code: 'EST-1',
    first_names: 'Ada',
    last_names: 'Lovelace',
  },
  course: {
    id: 'course-a',
    section: 'A',
    school_year_id: activeYear.id,
    academic_level_id: 'lv3',
    academic_level_name: '3.er Nivel',
    school_year_name: activeYear.name,
  },
};

function pageOf<T>(items: T[]): Page<T> {
  return {
    items,
    page: 1,
    page_size: 25,
    total_pages: 1,
    total_items: items.length,
  };
}

type ListApi = {
  createForm: FormGroup;
  expectedLevelInfo(): string | null;
  expectedLevelWarning(): string | null;
  openCreateDialog(): void;
  openQuickAction(e: EnrollmentResponse, status: EnrollmentStatus): void;
  quickReason: FormControl;
  submitQuickAction(): void;
  openSectionDialog(e: EnrollmentResponse): void;
  sectionError(): string | null;
  submitSection(): void;
};

function ensureDialogPolyfill(): void {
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
}

describe('Matrículas — flujo de excepciones (ADR-0027)', () => {
  let fixture: ComponentFixture<EnrollmentsListComponent>;
  let updateStatus: ReturnType<typeof vi.fn>;
  let changeSection: ReturnType<typeof vi.fn>;
  let previousStatus: string;

  beforeEach(() => {
    ensureDialogPolyfill();
    previousStatus = 'promoted';
    updateStatus = vi.fn().mockImplementation(
      (_id: string, input: { status: EnrollmentStatus }) =>
        of({ ...enrollmentRow, ...input }),
    );
    changeSection = vi.fn().mockReturnValue(
      of({ ...enrollmentRow, course_id: 'course-b' }),
    );
    TestBed.resetTestingModule();
    TestBed.configureTestingModule({
      imports: [EnrollmentsListComponent],
      providers: [
        {
          provide: EnrollmentService,
          useValue: {
            listEnrollments: (params?: { student_id?: string }) =>
              of(
                params?.student_id
                  ? pageOf([
                      {
                        ...enrollmentRow,
                        id: 'previous',
                        status: previousStatus,
                        course: {
                          ...enrollmentRow.course!,
                          school_year_id: closedYear.id,
                          academic_level_id: 'lv2',
                          academic_level_name: '2.do Nivel',
                          section: 'A',
                          school_year_name: closedYear.name,
                        },
                      },
                    ])
                  : pageOf([enrollmentRow]),
              ),
            listCourses: () =>
              of(
                pageOf([
                  course('course-a', 'A', 'lv3'),
                  course('course-b', 'B', 'lv3'),
                  course('course-repeat', 'A', 'lv2', 2, '2.do Nivel'),
                ]),
              ),
            updateEnrollmentStatus: updateStatus,
            changeSection,
          },
        },
        {
          provide: AcademicCalendarService,
          useValue: {
            listSchoolYears: () => of(pageOf([activeYear, closedYear])),
            listAcademicLevels: () =>
              of([level('lv2', 2, '2.do Nivel'), level('lv3', 3, '3.er Nivel')]),
          },
        },
        provideRouter([]),
        {
          provide: ActivatedRoute,
          useValue: { snapshot: { queryParamMap: convertToParamMap({}) } },
        },
      ],
    }).overrideComponent(EnrollmentsListComponent, {
      remove: { imports: [MiCursoComponent] },
      add: { imports: [MiCursoStubComponent] },
    });
    TestBed.inject(SessionService).start({
      token: 'jwt-fake',
      username: 'director',
      expires_at: '2030-01-01T00:00:00Z',
      user_id: 'user-1',
      employee_id: 'employee-1',
      email: 'director@example.com',
      role: Role.Director,
    });
    fixture = TestBed.createComponent(EnrollmentsListComponent);
    fixture.detectChanges();
  });

  function api(): ListApi {
    return fixture.componentInstance as unknown as ListApi;
  }

  it('preselecciona el curso esperado y solo advierte si el usuario lo cambia', async () => {
    const component = api();
    component.openCreateDialog();
    component.createForm.controls['student_id'].setValue('s1');
    await fixture.whenStable();
    fixture.detectChanges();

    expect(component.createForm.controls['course_id'].value).toBe('course-a');
    expect(component.expectedLevelInfo()).toContain(
      'Curso sugerido automáticamente: promovido de 2.do Nivel (Año Escolar 2025-2026)',
    );
    expect(component.expectedLevelWarning()).toBeNull();

    // `course-repeat` ya está en el catálogo del año activo y es de 2.do Nivel.
    component.createForm.controls['course_id'].setValue('course-repeat');
    fixture.detectChanges();
    expect(component.expectedLevelWarning()).toContain('3.er Nivel');
  });

  it('repite el nivel cuando el estudiante viene como repitiente', async () => {
    previousStatus = 'repeating';
    const component = api();
    component.openCreateDialog();
    component.createForm.controls['student_id'].setValue('s1');
    await fixture.whenStable();
    fixture.detectChanges();
    expect(component.expectedLevelInfo()).toContain('repite 2.do Nivel');
  });

  it('guarda el motivo del retiro y actualiza la fila sin navegar', () => {
    const component = api();
    component.openQuickAction(enrollmentRow, 'withdrawn');
    component.quickReason.setValue('Salida voluntaria');
    component.submitQuickAction();
    fixture.detectChanges();

    expect(updateStatus).toHaveBeenCalledWith('e1', {
      status: 'withdrawn',
      withdrawal_date: expect.any(String),
      reason: 'Salida voluntaria',
    });
    expect(component.expectedLevelWarning()).toBeNull();
    const row = fixture.nativeElement.querySelector('[data-enrollment-id="e1"]');
    expect(row.textContent).toContain('Retirada');
  });

  it('cambia de sección y traduce el error de notas registradas', () => {
    const component = api();
    component.openSectionDialog(enrollmentRow);
    component.submitSection();
    expect(changeSection).toHaveBeenCalledWith('e1', { course_id: 'course-b' });

    changeSection.mockReturnValueOnce(
      throwError(() => ({ error: { error: 'enrollment_has_grades' } })),
    );
    component.openSectionDialog(enrollmentRow);
    component.submitSection();
    expect(component.sectionError()).toContain(
      'ya tiene evaluaciones o notas registradas en la sección actual',
    );
  });
});
