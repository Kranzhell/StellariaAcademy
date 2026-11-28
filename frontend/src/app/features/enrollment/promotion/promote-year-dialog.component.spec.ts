import { ComponentFixture, TestBed } from '@angular/core/testing';
import { By } from '@angular/platform-browser';
import { of, throwError } from 'rxjs';
import { beforeEach, describe, expect, it, vi } from 'vitest';

import { Permission } from '@core/auth/permissions';
import { SessionService } from '@core/session/session.service';
import { AcademicCalendarService } from '@features/academic-calendar/academic-calendar.service';
import {
  PromoteYearPreviewResponse,
  PromoteYearResponse,
  SchoolYearResponse,
} from '@features/academic-calendar/academic-calendar.types';
import { EnrollmentService } from '../enrollment.service';
import { CourseResponse } from '../enrollment.types';
import { PromoteYearDialogComponent } from './promote-year-dialog.component';

const activeYear: SchoolYearResponse = {
  id: 'year-active',
  code: '2026-2027',
  name: 'Año 2026-2027',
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
  name: 'Año 2025-2026',
  status: 'closed',
};

function course(id: string, section: string, capacity: number): CourseResponse {
  return {
    id,
    school_year_id: activeYear.id,
    academic_level_id: 'level-primary-1',
    section,
    homeroom_teacher_id: null,
    max_capacity: capacity,
    enrolled_count: 0,
    grading_regime: 'qualitative_primary',
    school_year: activeYear,
    academic_level: {
      id: 'level-primary-1',
      level_number: 1,
      name: '1.er Grado',
      stage: 'primary',
      grading_regime: 'qualitative_primary',
    },
    homeroom_teacher: null,
  };
}

const sourceCourse: CourseResponse = {
  ...course('source', 'U', 30),
  school_year_id: closedYear.id,
  school_year: closedYear,
  academic_level: {
    id: 'level-preschool-3',
    level_number: 3,
    name: '3.er Nivel',
    stage: 'preschool',
    grading_regime: 'descriptive',
  },
};

function preview(deficit: boolean, plannedCount = 2): PromoteYearPreviewResponse {
  return {
    source_school_year_id: closedYear.id,
    source_school_year_name: closedYear.name,
    target_school_year_id: activeYear.id,
    target_school_year_name: activeYear.name,
    planned: Array.from({ length: plannedCount }, (_, index) => ({
      enrollment_id: `e${index + 1}`,
      student_id: `s${index + 1}`,
      student_name: `Estudiante ${index + 1}`,
      source_course_id: sourceCourse.id,
      source_status: 'promoted',
      target_course_id: index % 2 === 0 ? 'course-a' : 'course-b',
      mapping: 'balanced',
    })),
    skipped: [
      {
        enrollment_id: 'skip-1',
        student_name: 'Ya matriculada',
        status: 'promoted',
        reason: 'already_enrolled',
      },
    ],
    courses: ['course-a', 'course-b'].map((id) => ({
      course_id: id,
      planned_incoming: 1,
      current_active: deficit ? 30 : 0,
      max_capacity: 30,
      free_slots: deficit ? 0 : 30,
      capacity_deficit: deficit ? 1 : 0,
      proposed_capacity: deficit ? 31 : 30,
      can_auto_expand: deficit,
    })),
    planned_count: plannedCount,
    skipped_unresolved: 0,
    capacity_conflicts: deficit ? 2 : 0,
  };
}

const result: PromoteYearResponse = {
  created: 2,
  skipped_ineligible: 0,
  skipped_already_enrolled: 1,
  skipped_unresolved: 0,
  expanded_courses: ['course-a'],
  created_enrollment_ids: ['new-1', 'new-2'],
  courses: [],
};

type DialogApi = {
  changeTarget(enrollmentId: string, courseId: string): void;
  submit(): void;
  canSubmit(): boolean;
};

describe('PromoteYearDialogComponent', () => {
  let fixture: ComponentFixture<PromoteYearDialogComponent>;
  let getPreview: ReturnType<typeof vi.fn>;
  let promoteYear: ReturnType<typeof vi.fn>;
  let canManage: boolean;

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

  beforeEach(() => {
    ensureDialogPolyfill();
    canManage = false;
    getPreview = vi.fn().mockReturnValue(of(preview(true)));
    promoteYear = vi.fn().mockReturnValue(of(result));
    TestBed.resetTestingModule();
    TestBed.configureTestingModule({
      imports: [PromoteYearDialogComponent],
      providers: [
        {
          provide: AcademicCalendarService,
          useValue: {
            listSchoolYears: () => of({ items: [closedYear, activeYear], page: 1, page_size: 50, total_pages: 1, total_items: 2 }),
            getPromoteYearPreview: getPreview,
            promoteYear,
          },
        },
        {
          provide: EnrollmentService,
          useValue: {
            listCourses: () =>
              of({
                items: [sourceCourse, course('course-a', 'A', 30), course('course-b', 'B', 30)],
                page: 1,
                page_size: 50,
                total_pages: 1,
                total_items: 2,
              }),
          },
        },
      ],
    });
    vi.spyOn(TestBed.inject(SessionService), 'can').mockImplementation(
      (permission) => canManage && permission === Permission.CourseManage,
    );
  });

  function render(currentPreview: PromoteYearPreviewResponse = preview(true)): void {
    getPreview.mockReturnValue(of(currentPreview));
    fixture = TestBed.createComponent(PromoteYearDialogComponent);
    fixture.componentRef.setInput('open', true);
    fixture.componentRef.setInput('targetSchoolYear', activeYear);
    fixture.detectChanges();
  }

  it('agrupa los estudiantes por curso destino y traduce las omisiones', () => {
    render();
    const groups = fixture.nativeElement.querySelectorAll('[data-testid="promote-year-group"]');
    expect(groups.length).toBe(2);
    expect(fixture.nativeElement.textContent).toContain('1.er Grado · Sección A');
    expect(fixture.nativeElement.textContent).toContain('Origen: 3.er Nivel · Sección Única');
    expect(fixture.nativeElement.textContent).toContain('Faltan 1 cupos');
    expect(fixture.nativeElement.textContent).toContain(
      'Ya tiene matrícula viva en el año destino',
    );
  });

  it('aplica mapping_overrides al confirmar', () => {
    render(preview(false));
    const api = fixture.componentInstance as unknown as DialogApi;
    api.changeTarget('e1', 'course-b');
    api.submit();
    expect(promoteYear).toHaveBeenCalledWith(
      activeYear.id,
      expect.objectContaining({
        source_school_year_id: closedYear.id,
        mapping_overrides: [{ enrollment_id: 'e1', target_course_id: 'course-b' }],
      }),
    );
  });

  it('deshabilita el botón con déficit y sin permiso para ampliar cupo', () => {
    render();
    const api = fixture.componentInstance as unknown as DialogApi;
    expect(api.canSubmit()).toBe(false);
    const button = fixture.debugElement.query(
      By.css('[data-testid="promote-year-submit"]'),
    ).nativeElement as HTMLButtonElement;
    expect(button.disabled).toBe(true);
    expect(
      fixture.nativeElement.querySelector('[data-testid="promote-year-capacity-notice"]')
        .textContent,
    ).toContain('no tienes permiso');
  });

  it('permite ampliar cupo con CourseManage y muestra el resumen', () => {
    canManage = true;
    render();
    fixture.detectChanges();
    const checkbox = fixture.nativeElement.querySelector('[data-testid="promote-year-auto-expand"] input');
    expect(checkbox).not.toBeNull();
    checkbox.click();
    fixture.detectChanges();
    const api = fixture.componentInstance as unknown as DialogApi;
    expect(api.canSubmit()).toBe(true);
    api.submit();
    fixture.detectChanges();
    expect(promoteYear).toHaveBeenCalledWith(
      activeYear.id,
      expect.objectContaining({ auto_expand_capacity: true }),
    );
    expect(fixture.nativeElement.querySelector('[data-testid="promote-year-summary"]')).not.toBeNull();
    expect(fixture.nativeElement.textContent).toContain('2 matrículas creadas');
    expect(fixture.nativeElement.textContent).toContain('1 cupos ampliados');
  });

  it('deshabilita la promoción cuando no hay estudiantes pendientes', () => {
    render(preview(false, 0));
    fixture.detectChanges();
    const api = fixture.componentInstance as unknown as DialogApi;
    expect(api.canSubmit()).toBe(false);
    expect(fixture.nativeElement.textContent).toContain(
      'No hay estudiantes promocionables en el año origen.',
    );
  });

  it('muestra el error del backend sin cerrar el diálogo', () => {
    promoteYear.mockReturnValue(throwError(() => ({ error: { error: 'conflict', description: 'Fallo' } })));
    render(preview(false));
    const api = fixture.componentInstance as unknown as DialogApi;
    api.submit();
    fixture.detectChanges();
    const error = fixture.nativeElement.querySelector('[role="alert"]');
    expect(error).not.toBeNull();
    expect(api.canSubmit()).toBe(true);
  });
});
