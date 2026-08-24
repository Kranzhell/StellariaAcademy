import { TestBed } from '@angular/core/testing';
import { provideRouter } from '@angular/router';
import { of, throwError } from 'rxjs';
import { describe, expect, it, beforeEach, vi } from 'vitest';

import { GradingService } from '@features/grading/grading.service';
import { GradebookComponent } from './gradebook.component';

describe('GradebookComponent', () => {
  let grading: { getGradebook: ReturnType<typeof vi.fn> };

  beforeEach(() => {
    grading = {
      getGradebook: vi.fn(),
    };
    TestBed.configureTestingModule({
      imports: [GradebookComponent],
      providers: [
        provideRouter([]),
        { provide: GradingService, useValue: grading },
      ],
    });
  });

  it('renders payload from grading.getGradebook on init', async () => {
    grading.getGradebook.mockReturnValue(
      of({
        course_subject: {
          id: 'cs-1',
          course_id: 'c-1',
          subject_id: 's-1',
          course_section: 'A',
          subject_name: 'Matemática',
          grading_scale: 'quantitative_1_20',
          course_stage: 'primary',
        },
        term: { id: 't-1', term_number: 1, name: 'Primer lapso' },
        evaluations: [],
        enrollments: [],
        grades: [],
        term_result: null,
      }),
    );
    TestBed.runInInjectionContext(() => undefined);

    const fixture = TestBed.createComponent(GradebookComponent);
    fixture.componentRef.setInput('courseSubjectId', 'cs-1');
    fixture.componentRef.setInput('termId', 't-1');
    fixture.detectChanges();

    expect(grading.getGradebook).toHaveBeenCalledWith('cs-1', 't-1');
    const text = (fixture.nativeElement as HTMLElement).textContent ?? '';
    expect(text).toContain('Matemática');
    expect(text).toContain('Cuantitativa 1–20');
  });

  it('shows 404-specific copy when grading returns 404', () => {
    grading.getGradebook.mockReturnValue(
      throwError(() => ({ status: 404, error: { message: 'not found' } })),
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
});
