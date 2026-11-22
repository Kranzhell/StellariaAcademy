import { TestBed } from '@angular/core/testing';
import { provideRouter, Router } from '@angular/router';
import { of, throwError } from 'rxjs';
import { describe, expect, it, beforeEach, vi } from 'vitest';

import { Role } from '@core/auth/permissions';
import { SessionService } from '@core/session/session.service';
import { GradingService } from '@features/grading/grading.service';
import { HomeComponent } from './home.component';

describe('HomeComponent', () => {
  let grading: { getMyScope: ReturnType<typeof vi.fn> };

  beforeEach(() => {
    sessionStorage.clear();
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
    const html = fixture.nativeElement.outerHTML as string;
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
    const html = fixture.nativeElement.outerHTML as string;
    expect(html).toContain('data-testid="gradebook-picker"');
    expect(html).toContain('Matemática · A');
    expect(html).toContain('Lapso 1 · Primer lapso');
    expect(html).toContain('data-testid="open-gradebook"');
  });

  it('redirige al docente a la planilla y oculta los listados administrativos', () => {
    TestBed.inject(SessionService).start({
      token: 'jwt-test',
      username: 'docente',
      expires_at: '2030-01-01T00:00:00Z',
      user_id: '00000000-0000-0000-0000-000000000001',
      employee_id: '00000000-0000-0000-0000-0000000000b1',
      email: 'docente@example.com',
      role: Role.Teacher,
    });
    const navigate = vi.spyOn(TestBed.inject(Router), 'navigate').mockResolvedValue(true);
    grading.getMyScope.mockReturnValue(
      of({
        stages: ['primary'],
        course_subjects: [
          {
            id: 'cs-1',
            course_id: 'c-1',
            course_section: 'A',
            subject_id: 's-1',
            subject_name: 'Matemática',
            grading_regime: 'qualitative_primary',
            course_stage: 'primary',
            can_write: true,
            available_terms: [{ id: 't-1', term_number: 1, name: 'Lapso 1' }],
          },
        ],
      }),
    );
    const fixture = TestBed.createComponent(HomeComponent);
    fixture.detectChanges();

    expect(navigate).toHaveBeenCalledWith(['/grading/gradebook'], {
      queryParams: { course_subject_id: 'cs-1', term_id: 't-1' },
      replaceUrl: true,
    });
    const html = fixture.nativeElement.outerHTML as string;
    expect(html).toContain('data-testid="teacher-shortcuts"');
    expect(html).not.toContain('Resultados anuales');
  });

  it('conserva el picker real y no duplica el acordeón con tarjetas estáticas', () => {
    grading.getMyScope.mockReturnValue(
      of({
        stages: [],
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
            available_terms: [{ id: 't-1', term_number: 1, name: 'Primer lapso' }],
          },
        ],
      }),
    );
    const fixture = TestBed.createComponent(HomeComponent);
    fixture.detectChanges();
    const root = fixture.nativeElement as HTMLElement;

    expect(root.querySelector('[data-testid="gradebook-picker"]')).not.toBeNull();
    expect(root.querySelector('[data-testid="teacher-shortcuts"]')).toBeNull();
    expect(root.querySelector('nav[aria-label="Secciones de calificaciones"]')).toBeNull();
    expect(root.querySelector('a[href="/grading/evaluations"]')).toBeNull();
    expect(root.querySelector('a[href="/grading/term-results"]')).toBeNull();
    expect(root.querySelector('a[href="/grading/annual-results"]')).toBeNull();
    expect(root.querySelector('a[href="/grading/report-card"]')).toBeNull();
  });

  it('shows error copy when my-scope fails to load', () => {
    grading.getMyScope.mockReturnValue(throwError(() => new Error('boom')));
    const fixture = TestBed.createComponent(HomeComponent);
    fixture.detectChanges();
    const html = fixture.nativeElement.outerHTML as string;
    expect(html).toContain('data-testid="load-error"');
    expect(html).toContain('boom');
  });
});
