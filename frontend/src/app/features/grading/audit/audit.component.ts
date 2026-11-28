import { Component, DestroyRef, computed, effect, inject, signal } from '@angular/core';
import { takeUntilDestroyed } from '@angular/core/rxjs-interop';
import { ActivatedRoute, Router, RouterLink } from '@angular/router';

import { getApiErrorMessage } from '@core/errors/api-error';
import { AcademicCalendarService } from '@features/academic-calendar/academic-calendar.service';
import {
  AcademicTermResponse,
  SchoolYearResponse,
  schoolYearOptionLabel,
} from '@features/academic-calendar/academic-calendar.types';
import { GradingService } from '@features/grading/grading.service';
import { AuditCourseRow, AuditSummaryResponse } from '@features/grading/grading.types';

type StatusFilter = 'all' | 'pending' | 'ready';

/** Auditoría de notas para Dirección, Coordinación y Administración. */
@Component({
  selector: 'stl-grading-audit',
  imports: [RouterLink],
  templateUrl: './audit.component.html',
  styleUrl: './audit.component.scss',
})
export class AuditComponent {
  private readonly calendar = inject(AcademicCalendarService);
  private readonly grading = inject(GradingService);
  private readonly route = inject(ActivatedRoute);
  private readonly router = inject(Router);
  private readonly destroyRef = inject(DestroyRef);

  protected readonly yearLabel = schoolYearOptionLabel;
  protected readonly years = signal<SchoolYearResponse[]>([]);
  protected readonly terms = signal<AcademicTermResponse[]>([]);
  protected readonly yearId = signal('');
  protected readonly termId = signal('');
  protected readonly status = signal<StatusFilter>('all');
  protected readonly query = signal('');
  protected readonly summary = signal<AuditSummaryResponse | null>(null);
  protected readonly loading = signal(true);
  protected readonly error = signal<string | null>(null);
  protected readonly expanded = signal<ReadonlySet<string>>(new Set<string>());

  protected readonly filteredCourses = computed(() => {
    const courses = this.summary()?.courses ?? [];
    const status = this.status();
    const needle = this.query().trim().toLocaleLowerCase('es');
    return courses.filter((course) => {
      if (status === 'pending' && course.status !== 'pending') return false;
      if (status === 'ready' && course.status !== 'ready') return false;
      if (!needle) return true;
      const haystack = [
        course.level_name,
        course.section,
        course.homeroom_teacher_name ?? '',
        ...course.subjects.map((subject) => `${subject.subject_name} ${subject.teacher_name ?? ''}`),
      ]
        .join(' ')
        .toLocaleLowerCase('es');
      return haystack.includes(needle);
    });
  });

  constructor() {
    const params = this.route.snapshot.queryParamMap;
    const requestedYear = params.get('school_year_id') ?? '';
    const requestedTerm = params.get('term_id') ?? '';
    const requestedStatus = params.get('status');
    if (requestedStatus === 'pending' || requestedStatus === 'ready') {
      this.status.set(requestedStatus);
    }
    this.query.set(params.get('q') ?? '');

    this.calendar
      .listSchoolYears({ page: 1, page_size: 50 })
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (page) => {
          const years = page.items;
          this.years.set(years);
          const active = years.find((year) => year.status === 'active') ?? years[0];
          this.yearId.set(requestedYear || active?.id || '');
        },
        error: (err) => {
          this.error.set(getApiErrorMessage(err, 'No se pudieron cargar los años escolares.'));
          this.loading.set(false);
        },
      });

    effect(() => {
      const yearId = this.yearId();
      if (!yearId) return;
      this.calendar
        .listTerms(yearId)
        .pipe(takeUntilDestroyed(this.destroyRef))
        .subscribe({
          next: (terms) => {
            this.terms.set(terms);
            const open = terms.find((term) => term.is_open) ?? terms[0];
            this.termId.set(requestedTerm || open?.id || '');
          },
          error: (err) => {
            this.error.set(getApiErrorMessage(err, 'No se pudieron cargar los lapsos.'));
            this.loading.set(false);
          },
        });
    });

    effect(() => {
      const yearId = this.yearId();
      const termId = this.termId();
      if (!yearId || !termId) return;
      this.loading.set(true);
      this.error.set(null);
      this.grading
        .getAuditSummary(yearId, termId)
        .pipe(takeUntilDestroyed(this.destroyRef))
        .subscribe({
          next: (summary) => {
            this.summary.set(summary);
            this.loading.set(false);
          },
          error: (err) => {
            this.error.set(getApiErrorMessage(err, 'No se pudo cargar la auditoría de notas.'));
            this.loading.set(false);
          },
        });
    });
  }

  protected changeYear(value: string): void {
    this.yearId.set(value);
    this.termId.set('');
    this.persistQuery();
  }

  protected changeTerm(value: string): void {
    this.termId.set(value);
    this.persistQuery();
  }

  protected changeStatus(value: StatusFilter): void {
    this.status.set(value);
    this.persistQuery();
  }

  protected changeQuery(value: string): void {
    this.query.set(value);
    this.persistQuery();
  }

  protected toggle(courseId: string): void {
    const next = new Set(this.expanded());
    if (next.has(courseId)) {
      next.delete(courseId);
    } else {
      next.add(courseId);
    }
    this.expanded.set(next);
  }

  protected isExpanded(courseId: string): boolean {
    return this.expanded().has(courseId);
  }

  protected trackCourse(_: number, course: AuditCourseRow): string {
    return course.course_id;
  }

  private persistQuery(): void {
    void this.router.navigate([], {
      relativeTo: this.route,
      queryParams: {
        school_year_id: this.yearId() || null,
        term_id: this.termId() || null,
        status: this.status() === 'all' ? null : this.status(),
        q: this.query().trim() || null,
      },
      queryParamsHandling: 'merge',
      replaceUrl: true,
    });
  }
}
