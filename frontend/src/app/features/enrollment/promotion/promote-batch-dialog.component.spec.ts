import { ComponentFixture, TestBed } from '@angular/core/testing';
import { By } from '@angular/platform-browser';
import { of } from 'rxjs';
import { beforeEach, describe, expect, it, vi } from 'vitest';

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
  submit(): void;
};

describe('PromoteBatchDialogComponent', () => {
  let promoteBatch: ReturnType<typeof vi.fn>;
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
    TestBed.configureTestingModule({
      imports: [PromoteBatchDialogComponent],
      providers: [{ provide: EnrollmentService, useValue: { promoteBatch } }],
    });
  });

  function render(capacity = 2): void {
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
});
