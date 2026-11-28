import { TestBed } from '@angular/core/testing';
import { ActivatedRoute, convertToParamMap, provideRouter } from '@angular/router';
import { of } from 'rxjs';
import { beforeEach, describe, expect, it, vi } from 'vitest';

import { AcademicCalendarService } from '@features/academic-calendar/academic-calendar.service';
import { GradingService } from '@features/grading/grading.service';
import { AuditSummaryResponse } from '@features/grading/grading.types';

import { AuditComponent } from './audit.component';

const summary: AuditSummaryResponse = {
  school_year_id: 'year-1',
  school_year_name: '2026-2027',
  term: { id: 'term-1', term_number: 1, name: null, is_open: false, force_open: false },
  generated_at: '2026-11-23T00:00:00Z',
  kpis: { courses_total: 1, courses_ready: 0, courses_with_pending: 1, draft_evaluations: 1 },
  courses: [
    {
      course_id: 'course-1',
      level_name: '4.to Grado',
      section: 'A',
      stage: 'primary',
      grading_regime: 'qualitative_primary',
      homeroom_teacher_name: 'María Pérez',
      active_enrollments_count: 22,
      subjects_total: 1,
      subjects_ready: 0,
      subjects_with_pending: 1,
      draft_evaluations: 1,
      missing_grades: 4,
      status: 'pending',
      subjects: [
        {
          course_subject_id: 'cs-1',
          subject_name: 'Matemática',
          teacher_name: 'Luis Rojas',
          is_specialty: false,
          draft_evaluations: 1,
          published_evaluations: 1,
          loaded_grades: 18,
          expected_grades: 22,
          missing_grades: 4,
          results_consolidated_count: 18,
          status: 'pending',
        },
      ],
    },
  ],
};

describe('AuditComponent', () => {
  let grading: { getAuditSummary: ReturnType<typeof vi.fn> };

  beforeEach(() => {
    grading = { getAuditSummary: vi.fn().mockReturnValue(of(summary)) };
    const calendar = {
      listSchoolYears: vi.fn().mockReturnValue(
        of({
          items: [
            {
              id: 'year-1',
              code: '2026',
              name: '2026-2027',
              start_date: '2026-09-01',
              end_date: '2027-07-31',
              status: 'active',
              term_count: 3,
              open_terms: 1,
            },
            {
              id: 'year-0',
              code: '2025',
              name: '2025-2026',
              start_date: '2025-09-01',
              end_date: '2026-07-31',
              status: 'closed',
              term_count: 3,
              open_terms: 0,
            },
          ],
          page: 1,
          page_size: 50,
          total_pages: 1,
          total_items: 1,
        }),
      ),
      listTerms: vi
        .fn()
        .mockReturnValue(
          of([
            {
              id: 'term-1',
              school_year_id: 'year-1',
              term_number: 1,
              name: null,
              start_date: '2026-09-01',
              end_date: '2026-12-20',
              is_open: false,
              force_open: false,
            },
          ]),
        ),
    };
    TestBed.configureTestingModule({
      imports: [AuditComponent],
      providers: [
        provideRouter([]),
        { provide: GradingService, useValue: grading },
        { provide: AcademicCalendarService, useValue: calendar },
        {
          provide: ActivatedRoute,
          useValue: {
            snapshot: {
              queryParamMap: convertToParamMap({
                school_year_id: 'year-1',
                term_id: 'term-1',
                status: 'all',
              }),
            },
          },
        },
      ],
    });
  });

  it('muestra KPIs y el desglose por materia', () => {
    const fixture = TestBed.createComponent(AuditComponent);
    fixture.detectChanges();
    (fixture.nativeElement as HTMLElement)
      .querySelector<HTMLButtonElement>('[data-testid="audit-course-course-1"] button')
      ?.click();
    fixture.detectChanges();
    const html = fixture.nativeElement.outerHTML as string;
    expect(html).toContain('data-testid="audit-kpis"');
    expect(html).toContain('Auditoría de notas');
    expect(html).toContain('María Pérez');
    expect(html).toContain('Luis Rojas');
    expect(html).toContain('2025-2026 (Cerrado)');
    expect(grading.getAuditSummary).toHaveBeenCalledWith('year-1', 'term-1');
  });

  it('los deep-links conservan el lapso auditado y apuntan a la materia fila', () => {
    const fixture = TestBed.createComponent(AuditComponent);
    fixture.detectChanges();
    (fixture.nativeElement as HTMLElement)
      .querySelector<HTMLButtonElement>('[data-testid="audit-course-course-1"] button')
      ?.click();
    fixture.detectChanges();
    const links = Array.from(
      (fixture.nativeElement as HTMLElement).querySelectorAll<HTMLAnchorElement>('a[href]'),
    );
    const gradebook = links.find((link) => link.textContent?.includes('Revisar planilla'));
    const subjectLink = links.find((link) => link.textContent?.includes('Ver planilla'));
    const reportCard = links.find((link) => link.textContent?.includes('Boletines'));
    expect(gradebook?.getAttribute('href')).toContain('course_id=course-1');
    expect(gradebook?.getAttribute('href')).toContain('course_subject_id=cs-1');
    expect(gradebook?.getAttribute('href')).toContain('term_id=term-1');
    expect(subjectLink?.getAttribute('href')).toContain('course_id=course-1');
    expect(subjectLink?.getAttribute('href')).toContain('course_subject_id=cs-1');
    expect(subjectLink?.getAttribute('href')).toContain('term_id=term-1');
    expect(reportCard?.getAttribute('href')).toContain('course_id=course-1');
    expect(reportCard?.getAttribute('href')).toContain('term_id=term-1');
  });
});
