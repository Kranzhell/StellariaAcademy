import { ComponentFixture, TestBed } from '@angular/core/testing';
import { By } from '@angular/platform-browser';
import { of } from 'rxjs';
import { beforeEach, describe, expect, it, vi } from 'vitest';

import { Permission } from '@core/auth/permissions';
import { SessionService } from '@core/session/session.service';
import { EnrollmentService } from '../enrollment.service';
import {
  CourseResponse,
  EnrollmentResponse,
  PromoteBatchResponse,
} from '../enrollment.types';
import { PromoteBatchDialogComponent } from './promote-batch-dialog.component';

const course = (id: string, level: number, capacity: number): CourseResponse => ({
  id,
  school_year_id: `year-${level}`,
  academic_level_id: `level-${level}`,
  section: 'A',
  homeroom_teacher_id: null,
  max_capacity: capacity,
  enrolled_count: 0,
  grading_regime: 'qualitative_primary',
  school_year: null,
  academic_level: {
    id: `level-${level}`,
    level_number: level,
    name: `${level}.er Grado`,
    stage: 'primary',
    grading_regime: 'qualitative_primary',
  },
  homeroom_teacher: null,
});

const enrollment = (
  id: string,
  studentId: string,
  status: string,
): EnrollmentResponse => ({
  id,
  student_id: studentId,
  school_year_id: 'year-4',
  course_id: 'source',
  status,
  enrollment_date: '2025-09-01',
  withdrawal_date: null,
  student: {
    id: studentId,
    student_code: `EST-${studentId}`,
    first_names: 'Ada',
    last_names: studentId,
  },
  course: null,
});

const result: PromoteBatchResponse = {
  created: 1,
  skipped_already_enrolled: 0,
  skipped_graduated: 1,
  skipped_ineligible: 0,
  skipped_unselected: 1,
  created_enrollment_ids: ['new-1'],
};

type DialogApi = {
  onTargetChange(value: string): void;
  selectUpToCapacity(): void;
  submit(): void;
  targetId(): string;
};

describe('PromoteBatchDialogComponent', () => {
  let promoteBatch: ReturnType<typeof vi.fn>;
  let updateCourse: ReturnType<typeof vi.fn>;
  let fixture: ComponentFixture<PromoteBatchDialogComponent>;
  let api: DialogApi;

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
    promoteBatch = vi.fn().mockReturnValue(of(result));
    updateCourse = vi.fn().mockReturnValue(of(course('next', 5, 5)));
    TestBed.configureTestingModule({
      imports: [PromoteBatchDialogComponent],
      providers: [{ provide: EnrollmentService, useValue: { promoteBatch, updateCourse } }],
    });
  });

  function render(capacity = 2, canManage = false): void {
    vi.spyOn(TestBed.inject(SessionService), 'can').mockImplementation(
      (permission) => canManage && permission === Permission.CourseManage,
    );
    fixture = TestBed.createComponent(PromoteBatchDialogComponent);
    fixture.componentRef.setInput('open', true);
    fixture.componentRef.setInput('sourceCourse', course('source', 4, 30));
    fixture.componentRef.setInput('targetCourses', [
      course('next', 5, capacity),
      course('same', 4, capacity),
    ]);
    fixture.componentRef.setInput('sourceEnrollments', [
      enrollment('e-promoted', 's1', 'promoted'),
      enrollment('e-repeating', 's2', 'repeating'),
      enrollment('e-graduated', 's3', 'graduated'),
    ]);
    fixture.componentRef.setInput('allEnrollments', []);
    fixture.detectChanges();
    api = fixture.componentInstance as unknown as DialogApi;
  }

  function checkbox(id: string): HTMLInputElement {
    return fixture.debugElement.query(By.css(`[data-testid="promote-checkbox-${id}"]`))
      .nativeElement as HTMLInputElement;
  }

  it('preselecciona solo promovidos cuando el destino es el nivel siguiente', () => {
    render();
    api.onTargetChange('next');
    fixture.detectChanges();

    expect(checkbox('e-promoted').checked).toBe(true);
    expect(checkbox('e-repeating').checked).toBe(false);
    expect(promoteBatch).not.toHaveBeenCalled();

    api.submit();
    expect(promoteBatch).toHaveBeenCalledWith({
      source_course_id: 'source',
      target_course_id: 'next',
      enrollment_ids: ['e-promoted'],
    });
    fixture.detectChanges();
    expect(
      fixture.debugElement.query(By.css('[data-testid="promote-summary-created"]')),
    ).not.toBeNull();
  });

  it('preselecciona solo repitentes cuando el destino es el mismo nivel', () => {
    render();
    api.onTargetChange('same');
    fixture.detectChanges();

    expect(checkbox('e-promoted').checked).toBe(false);
    expect(checkbox('e-repeating').checked).toBe(true);
    expect(fixture.nativeElement.textContent).toContain('1 matrículas no seleccionables');
  });

  it('bloquea el envío cuando la selección supera el cupo disponible', () => {
    render(0);
    api.onTargetChange('next');
    fixture.detectChanges();

    expect(
      fixture.debugElement.query(By.css('[data-testid="promote-capacity-error"]')),
    ).not.toBeNull();
    const submit = fixture.debugElement.query(By.css('[data-testid="promote-submit"]'))
      .nativeElement as HTMLButtonElement;
    expect(submit.disabled).toBe(true);
    api.submit();
    expect(promoteBatch).not.toHaveBeenCalled();
  });

  it('abre en el destino natural, marca todos los promovidos y avisa que caben', () => {
    render(4);
    expect(api.targetId()).toBe('next');
    expect(checkbox('e-promoted').checked).toBe(true);
    expect(checkbox('e-repeating').checked).toBe(false);
    expect(
      fixture.debugElement.query(By.css('[data-testid="promote-fits-all"]')).nativeElement
        .textContent,
    ).toContain('Caben todos: 1 de 4 cupos disponibles');
    const route = fixture.debugElement.query(By.css('[data-testid="promote-route"]'));
    expect(route.nativeElement.textContent).toContain('De: 4.er Grado · Sección A');
    expect(route.nativeElement.textContent).toContain('→ A: 5.er Grado · Sección A');
    expect(fixture.nativeElement.textContent).toContain('EST-s1');
    expect(fixture.nativeElement.textContent).not.toContain('cohorte');
    expect(fixture.nativeElement.textContent).not.toContain('misma transacción');
  });

  it('permite llenar el cupo y ampliarlo dentro del modal con CourseManage', () => {
    render(0, true);
    expect(
      fixture.debugElement.query(By.css('[data-testid="promote-capacity-error"]')).nativeElement
        .textContent,
    ).toContain('1 estudiantes superan el cupo');

    const expand = fixture.debugElement.query(By.css('[data-testid="promote-expand-capacity"]'));
    expect(expand).not.toBeNull();
    expect(expand.nativeElement.textContent).toContain('Ampliar cupo de 0 a 1');
    expand.nativeElement.click();
    expect(updateCourse).toHaveBeenCalledWith('next', { max_capacity: 1 });
  });

  it('conserva la selección entre secciones del mismo nivel y la recalcula al cambiar de nivel', () => {
    render(4);
    api.onTargetChange('same');
    fixture.detectChanges();
    expect(checkbox('e-repeating').checked).toBe(true);
    expect(checkbox('e-promoted').checked).toBe(false);

    const sameB = course('same-b', 4, 4);
    fixture.componentRef.setInput('targetCourses', [
      ...(fixture.componentInstance as unknown as { targetCourses(): readonly CourseResponse[] }).targetCourses(),
      { ...sameB, section: 'B' },
    ]);
    api.onTargetChange('same-b');
    fixture.detectChanges();
    expect(checkbox('e-repeating').checked).toBe(true);

    api.onTargetChange('next');
    fixture.detectChanges();
    expect(checkbox('e-promoted').checked).toBe(true);
    expect(checkbox('e-repeating').checked).toBe(false);
  });

  it('muestra una nota discreta cuando no hay permiso para ampliar el cupo', () => {
    render(0, false);
    expect(
      fixture.debugElement.query(By.css('[data-testid="promote-expand-capacity"]')),
    ).toBeNull();
    expect(
      fixture.debugElement.query(By.css('[data-testid="promote-capacity-note"]')),
    ).not.toBeNull();
  });
});
