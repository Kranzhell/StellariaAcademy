import { TestBed } from '@angular/core/testing';
import { provideRouter } from '@angular/router';
import { of, throwError } from 'rxjs';
import { describe, expect, it, beforeEach, vi } from 'vitest';

import { GradingService } from '@features/grading/grading.service';
import { GradebookResponse, GradeResponse } from '@features/grading/grading.types';
import { GradebookComponent } from './gradebook.component';

const payload = (overrides: Partial<GradebookResponse> = {}): GradebookResponse => ({
  course_subject: {
    id: 'cs-1',
    course_id: 'c-1',
    subject_id: 's-1',
    course_section: 'A',
    subject_name: 'Matemática',
    course_stage: 'high_school',
    grading_regime: 'quantitative_1_20',
  },
  term: { id: 't-1', term_number: 1, name: 'Primer lapso' },
  evaluations: [
    {
      id: 'eval-1',
      course_subject_id: 'cs-1',
      term_id: 't-1',
      teacher_assignment_id: null,
      evaluation_number: 1,
      title: 'Examen 1',
      description: null,
      status: 'published',
      weight_percentage: '100.00',
      due_on: null,
      published_at: '2026-08-12T00:00:00Z',
      closed_at: null,
      created_at: '2026-08-12T00:00:00Z',
      updated_at: '2026-08-12T00:00:00Z',
      course_subject: null,
      term: null,
    },
  ],
  enrollments: [
    {
      id: 'enr-1',
      student_id: 'student-1',
      student_code: 'EST-1',
      first_names: 'Ana',
      last_names: 'Pérez',
      status: 'active',
    },
  ],
  grades: [],
  term_results: [],
  via_homeroom_view: false,
  can_write: true,
  ...overrides,
});

const grade = (quantitative_grade: string): GradeResponse => ({
  id: 'grade-1',
  enrollment_id: 'enr-1',
  course_subject_id: 'cs-1',
  evaluation_id: 'eval-1',
  graded_by_employee_id: null,
  quantitative_grade,
  qualitative_ebra: null,
  descriptive_progress: null,
  observation: null,
  graded_at: '2026-08-12T00:00:00Z',
  voided_at: null,
  voided_by_employee_id: null,
  void_reason: null,
  supersedes_grade_id: null,
  evaluation: null,
  via_homeroom_view: false,
});

describe('GradebookComponent', () => {
  let grading: {
    getGradebook: ReturnType<typeof vi.fn>;
    upsertGrade: ReturnType<typeof vi.fn>;
  };

  beforeEach(() => {
    grading = {
      getGradebook: vi.fn(),
      upsertGrade: vi.fn(),
    };
    TestBed.configureTestingModule({
      imports: [GradebookComponent],
      providers: [
        provideRouter([]),
        { provide: GradingService, useValue: grading },
      ],
    });
  });

  it('renders the matrix from grading.getGradebook on init', () => {
    grading.getGradebook.mockReturnValue(of(payload()));
    const fixture = TestBed.createComponent(GradebookComponent);
    fixture.componentRef.setInput('courseSubjectId', 'cs-1');
    fixture.componentRef.setInput('termId', 't-1');
    fixture.detectChanges();

    expect(grading.getGradebook).toHaveBeenCalledWith('cs-1', 't-1');
    const html = (fixture.nativeElement as HTMLElement).innerHTML;
    expect(html).toContain('data-testid="gradebook-matrix"');
    expect(html).toContain('Matemática');
    expect(html).toContain('Cuantitativa 1–20');
    expect(html).toContain('Ana Pérez');
    expect(html).toContain('Examen 1');
  });

  it('edits a cell with the quantitative regime and stores the response', () => {
    grading.getGradebook.mockReturnValue(of(payload()));
    grading.upsertGrade.mockReturnValue(of(grade('15.50')));
    const fixture = TestBed.createComponent(GradebookComponent);
    fixture.componentRef.setInput('courseSubjectId', 'cs-1');
    fixture.componentRef.setInput('termId', 't-1');
    fixture.detectChanges();

    const cell = fixture.nativeElement.querySelector(
      '[data-testid="cell-enr-1-eval-1"]',
    ) as HTMLInputElement;
    cell.value = '15.50';
    cell.dispatchEvent(new Event('change'));
    fixture.detectChanges();

    expect(grading.upsertGrade).toHaveBeenCalledWith('eval-1', 'enr-1', {
      quantitative_grade: 15.5,
    });
    expect(cell.value).toBe('15.50');
  });

  it('shows the read-only banner when can_write is false', () => {
    grading.getGradebook.mockReturnValue(of(payload({ can_write: false })));
    const fixture = TestBed.createComponent(GradebookComponent);
    fixture.componentRef.setInput('courseSubjectId', 'cs-1');
    fixture.componentRef.setInput('termId', 't-1');
    fixture.detectChanges();

    expect(
      fixture.nativeElement.querySelector('[data-testid="readonly-banner"]'),
    ).not.toBeNull();
    expect(
      fixture.nativeElement.querySelector('[data-testid="cell-enr-1-eval-1"]'),
    ).toBeNull();
  });

  it('shows the homeroom-view banner for a guide', () => {
    grading.getGradebook.mockReturnValue(
      of(payload({ can_write: false, via_homeroom_view: true })),
    );
    const fixture = TestBed.createComponent(GradebookComponent);
    fixture.componentRef.setInput('courseSubjectId', 'cs-1');
    fixture.componentRef.setInput('termId', 't-1');
    fixture.detectChanges();

    expect(
      fixture.nativeElement.querySelector('[data-testid="homeroom-banner"]'),
    ).not.toBeNull();
  });

  it('shows 404-specific copy when grading returns 404', () => {
    grading.getGradebook.mockReturnValue(
      throwError(() => ({ status: 404, error: { description: 'not found' } })),
    );
    const fixture = TestBed.createComponent(GradebookComponent);
    fixture.componentRef.setInput('courseSubjectId', 'cs-1');
    fixture.componentRef.setInput('termId', 't-1');
    fixture.detectChanges();

    const html = (fixture.nativeElement as HTMLElement).innerHTML;
    expect(html).toContain('no está en tu alcance');
  });

  it('reports missing params when no course_subject_id / term_id', () => {
    const fixture = TestBed.createComponent(GradebookComponent);
    fixture.componentRef.setInput('courseSubjectId', null);
    fixture.componentRef.setInput('termId', null);
    fixture.detectChanges();

    const html = (fixture.nativeElement as HTMLElement).innerHTML;
    expect(html).toContain('Faltan los parámetros');
    expect(grading.getGradebook).not.toHaveBeenCalled();
  });

  it('reverts the cell to the server value when the PUT fails', () => {
    grading.getGradebook.mockReturnValue(of(payload({ grades: [grade('15.50')] })));
    grading.upsertGrade.mockReturnValue(
      throwError(() => ({ status: 500, error: { description: 'boom' } })),
    );
    const fixture = TestBed.createComponent(GradebookComponent);
    fixture.componentRef.setInput('courseSubjectId', 'cs-1');
    fixture.componentRef.setInput('termId', 't-1');
    fixture.detectChanges();

    const cell = fixture.nativeElement.querySelector(
      '[data-testid="cell-enr-1-eval-1"]',
    ) as HTMLInputElement;
    expect(cell.value).toBe('15.50');

    cell.value = '18.00';
    cell.dispatchEvent(new Event('change'));
    fixture.detectChanges();

    expect(grading.upsertGrade).toHaveBeenCalled();
    expect(cell.value).toBe('15.50');
    expect(fixture.nativeElement.querySelector('[data-testid="save-error"]')).not.toBeNull();
  });

  it('marks closed evaluation columns as read-only', () => {
    grading.getGradebook.mockReturnValue(
      of(
        payload({
          evaluations: [{ ...payload().evaluations[0], status: 'closed' }],
          grades: [grade('15.50')],
        }),
      ),
    );
    const fixture = TestBed.createComponent(GradebookComponent);
    fixture.componentRef.setInput('courseSubjectId', 'cs-1');
    fixture.componentRef.setInput('termId', 't-1');
    fixture.detectChanges();

    expect(
      fixture.nativeElement.querySelector('[data-testid="closed-badge"]').textContent,
    ).toContain('Cerrada · solo lectura');
    expect(
      fixture.nativeElement.querySelector('[data-testid="cell-enr-1-eval-1"]'),
    ).toBeNull();
  });

  it('labels each editable cell with the student and the evaluation', () => {
    grading.getGradebook.mockReturnValue(of(payload()));
    const fixture = TestBed.createComponent(GradebookComponent);
    fixture.componentRef.setInput('courseSubjectId', 'cs-1');
    fixture.componentRef.setInput('termId', 't-1');
    fixture.detectChanges();

    const cell = fixture.nativeElement.querySelector(
      '[data-testid="cell-enr-1-eval-1"]',
    ) as HTMLInputElement;
    expect(cell.getAttribute('aria-label')).toBe('Nota de Ana Pérez en Examen 1');
  });
});
