import { Component, DestroyRef, computed, inject, signal } from '@angular/core';
import { RouterLink } from '@angular/router';
import { takeUntilDestroyed } from '@angular/core/rxjs-interop';

import { Role } from '@core/auth/permissions';
import { SessionService } from '@core/session/session.service';
import { EnrollmentService } from '@features/enrollment/enrollment.service';
import { CourseResponse, Page } from '@features/enrollment/enrollment.types';
import { TextInputComponent } from '@shared/text-input/text-input.component';

@Component({
  selector: 'stl-courses-list',
  imports: [RouterLink, TextInputComponent],
  templateUrl: './courses-list.component.html',
  styleUrl: './courses-list.component.scss',
})
export class CoursesListComponent {
  private readonly enrollment = inject(EnrollmentService);
  private readonly session = inject(SessionService);
  private readonly destroyRef = inject(DestroyRef);

  protected readonly items = signal<CourseResponse[]>([]);
  protected readonly nextCursor = signal<string | null>(null);
  protected readonly loading = signal(false);
  protected readonly searchTerm = signal('');

  /** UUID del empleado autenticado cuando el rol es Teacher (filtro homeroom client-side). */
  protected readonly myEmployeeId = computed(() => {
    const role = this.session.role();
    if (role !== Role.Teacher) {
      return null;
    }
    return this.session.user()?.employee_id ?? null;
  });

  protected readonly showHomeroomBanner = computed(() => this.myEmployeeId() !== null);

  /** Si hay employeeId del docente, filtra a los cursos donde es homeroom. */
  protected readonly filtered = computed(() => {
    const myId = this.myEmployeeId();
    const items = this.items();
    const base = myId ? items.filter((c) => c.homeroom_teacher_id === myId) : items;

    const term = this.searchTerm().trim().toLowerCase();
    if (!term) {
      return base;
    }
    return base.filter((c) => {
      const section = c.section ?? '';
      const sy = c.school_year?.name ?? '';
      const al = c.academic_level?.name ?? '';
      return `${section} ${sy} ${al}`.toLowerCase().includes(term);
    });
  });

  protected readonly hasMore = computed(() => this.nextCursor() !== null);
  protected readonly isEmpty = computed(() => this.items().length === 0 && !this.loading());
  protected readonly hasNoMatches = computed(
    () => this.searchTerm().trim().length > 0 && this.filtered().length === 0,
  );

  constructor() {
    this.loadPage(null);
  }

  protected loadPage(cursor: string | null): void {
    this.loading.set(true);
    this.enrollment
      .listCourses(cursor === null ? undefined : { cursor })
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (page: Page<CourseResponse>) => {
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

  protected courseTitle(c: CourseResponse): string {
    const levelName = c.academic_level?.name ?? 'Curso';
    const section = c.section ?? '';
    return `${levelName} ${section}`.trim();
  }

  protected schoolYearLabel(c: CourseResponse): string {
    return c.school_year?.name ?? '—';
  }

  protected levelLabel(c: CourseResponse): string {
    return c.academic_level?.name ?? '—';
  }
}