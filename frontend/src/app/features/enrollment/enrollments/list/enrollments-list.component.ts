import { Component, DestroyRef, computed, inject, signal } from '@angular/core';
import { RouterLink } from '@angular/router';
import { takeUntilDestroyed } from '@angular/core/rxjs-interop';

import { Role } from '@core/auth/permissions';
import { SessionService } from '@core/session/session.service';
import { EnrollmentService } from '@features/enrollment/enrollment.service';
import { EnrollmentResponse, Page } from '@features/enrollment/enrollment.types';
import {
  enrollmentStatusLabel,
  enrollmentStatusTone,
  formatDate,
} from '@features/enrollment/utils/enrollment-presentation';
import { TextInputComponent } from '@shared/text-input/text-input.component';

@Component({
  selector: 'stl-enrollments-list',
  imports: [RouterLink, TextInputComponent],
  templateUrl: './enrollments-list.component.html',
  styleUrl: './enrollments-list.component.scss',
})
export class EnrollmentsListComponent {
  private readonly enrollment = inject(EnrollmentService);
  private readonly session = inject(SessionService);
  private readonly destroyRef = inject(DestroyRef);

  /// Lista cruda de cursos homeroom del docente (para el filtro client-side).
  /// Se carga al entrar y se cachea mientras el componente vive.
  protected readonly myHomeroomCourseIds = signal<Set<string> | null>(null);

  protected readonly items = signal<EnrollmentResponse[]>([]);
  protected readonly nextCursor = signal<string | null>(null);
  protected readonly loading = signal(false);
  protected readonly searchTerm = signal('');

  protected readonly isTeacher = computed(() => this.session.role() === Role.Teacher);

  /** Filtra client-side: si el rol es Teacher, deja solo las matrículas
   * cuyo `course_id` está en `myHomeroomCourseIds` (los cursos donde el
   * docente es guía). Para otros roles, devuelve todos los items. */
  protected readonly filtered = computed(() => {
    const ids = this.myHomeroomCourseIds();
    const base = ids !== null ? this.items().filter((e) => ids.has(e.course_id)) : this.items();

    const term = this.searchTerm().trim().toLowerCase();
    if (!term) {
      return base;
    }
    return base.filter((e) => {
      const code = e.student?.student_code ?? '';
      const section = e.course?.section ?? '';
      const status = e.status ?? '';
      return `${code} ${section} ${status}`.toLowerCase().includes(term);
    });
  });

  protected readonly hasMore = computed(() => this.nextCursor() !== null);
  protected readonly isEmpty = computed(() => this.items().length === 0 && !this.loading());
  protected readonly hasNoMatches = computed(
    () => this.searchTerm().trim().length > 0 && this.filtered().length === 0,
  );

  constructor() {
    this.loadHomeroomCourseIdsIfTeacher();
    this.loadPage(null);
  }

  private loadHomeroomCourseIdsIfTeacher(): void {
    if (!this.isTeacher()) {
      return;
    }
    const employeeId = this.session.user()?.employee_id;
    if (!employeeId) {
      this.myHomeroomCourseIds.set(new Set());
      return;
    }
    this.enrollment
      .listCourses({ homeroom_teacher_id: employeeId })
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (page: Page<{ id: string }>) => {
          this.myHomeroomCourseIds.set(new Set(page.items.map((c) => c.id)));
        },
        error: () => {
          this.myHomeroomCourseIds.set(new Set());
        },
      });
  }

  protected loadPage(cursor: string | null): void {
    this.loading.set(true);
    this.enrollment
      .listEnrollments(cursor === null ? undefined : { cursor })
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (page: Page<EnrollmentResponse>) => {
          this.items.update((current) => (cursor === null ? page.items : [...current, ...page.items]));
          this.nextCursor.set(page.next_cursor);
          this.loading.set(false);
        },
        error: () => {
          this.loading.set(false);
        },
      });
  }

  protected loadMore(): void {
    const cursor = this.nextCursor();
    if (cursor) {
      this.loadPage(cursor);
    }
  }

  protected onSearch(value: string): void {
    this.searchTerm.set(value);
  }

  protected clearSearch(): void {
    this.searchTerm.set('');
  }

  protected studentCode(e: EnrollmentResponse): string {
    return e.student?.student_code ?? '—';
  }

  protected sectionLabel(e: EnrollmentResponse): string {
    return e.course?.section ?? '—';
  }

  protected statusLabel(e: EnrollmentResponse): string {
    return enrollmentStatusLabel(e.status);
  }

  protected statusTone(e: EnrollmentResponse): string {
    return enrollmentStatusTone(e.status);
  }

  protected enrollmentDateLabel(e: EnrollmentResponse): string {
    return formatDate(e.enrollment_date);
  }
}