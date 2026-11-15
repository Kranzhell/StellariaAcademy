import { TestBed } from '@angular/core/testing';
import { provideRouter } from '@angular/router';
import { of, throwError } from 'rxjs';
import { describe, expect, it, beforeEach, vi } from 'vitest';

import { GradingService } from '@features/grading/grading.service';
import { HomeComponent } from './home.component';

describe('HomeComponent', () => {
  let grading: { getMyScope: ReturnType<typeof vi.fn> };

  beforeEach(() => {
    grading = {
      getMyScope: vi.fn(),
    };
    TestBed.configureTestingModule({
      imports: [HomeComponent],
      providers: [
        provideRouter([]),
        { provide: GradingService, useValue: grading },
      ],
    });
  });

  it('renders stage-aware banner with one badge per stage', () => {
    grading.getMyScope.mockReturnValue(
      of({
        stages: ['preschool', 'primary'],
        course_subjects: [],
      }),
    );
    const fixture = TestBed.createComponent(HomeComponent);
    fixture.detectChanges();
    const html = fixture.nativeElement.innerHTML as string;
    expect(html).toContain('data-testid="stage-banner"');
    expect(html).toContain('Preescolar');
    expect(html).toContain('Primaria');
    expect(html).not.toContain('Bachillerato');
  });

  it('renders the gradebook picker with one option per course_subject', () => {
    grading.getMyScope.mockReturnValue(
      of({
        stages: ['high_school'],
        course_subjects: [
          {
            id: 'cs-1',
            course_id: 'c-1',
            course_section: 'A',
            subject_id: 's-1',
            subject_name: 'Matemática',
            grading_regime: 'quantitative_1_20',
            course_stage: 'high_school',
            can_write: true,
            available_terms: [
              { id: 't-1', term_number: 1, name: 'Primer lapso' },
            ],
          },
        ],
      }),
    );
    const fixture = TestBed.createComponent(HomeComponent);
    fixture.detectChanges();
    const html = fixture.nativeElement.innerHTML as string;
    expect(html).toContain('data-testid="gradebook-picker"');
    expect(html).toContain('Matemática · A');
    expect(html).toContain('Lapso 1 · Primer lapso');
    expect(html).toContain('data-testid="open-gradebook"');
  });

  it('shows error copy when my-scope fails to load', () => {
    grading.getMyScope.mockReturnValue(throwError(() => new Error('boom')));
    const fixture = TestBed.createComponent(HomeComponent);
    fixture.detectChanges();
    const html = fixture.nativeElement.innerHTML as string;
    expect(html).toContain('data-testid="load-error"');
    expect(html).toContain('No se pudo cargar tu alcance');
  });
});
