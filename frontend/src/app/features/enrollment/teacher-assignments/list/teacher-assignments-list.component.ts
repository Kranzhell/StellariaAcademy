import { Component, DestroyRef, computed, inject, signal } from '@angular/core';
import { RouterLink } from '@angular/router';
import { takeUntilDestroyed } from '@angular/core/rxjs-interop';

import { EnrollmentService } from '@features/enrollment/enrollment.service';
import { Page, TeacherAssignmentResponse } from '@features/enrollment/enrollment.types';
import { formatDate } from '@features/enrollment/utils/enrollment-presentation';
import { TextInputComponent } from '@shared/text-input/text-input.component';

@Component({
  selector: 'stl-teacher-assignments-list',
  imports: [RouterLink, TextInputComponent],
  templateUrl: './teacher-assignments-list.component.html',
  styleUrl: './teacher-assignments-list.component.scss',
})
export class TeacherAssignmentsListComponent {
  private readonly enrollment = inject(EnrollmentService);
  private readonly destroyRef = inject(DestroyRef);

  protected readonly items = signal<TeacherAssignmentResponse[]>([]);
  protected readonly nextCursor = signal<string | null>(null);
  protected readonly loading = signal(false);
  protected readonly searchTerm = signal('');

  protected readonly hasMore = computed(() => this.nextCursor() !== null);
  protected readonly isEmpty = computed(() => this.items().length === 0 && !this.loading());
  protected readonly hasNoMatches = computed(
    () => this.searchTerm().trim().length > 0 && this.filtered().length === 0,
  );

  /** Filtra client-side por role, status y código de empleado. */
  protected readonly filtered = computed(() => {
    const term = this.searchTerm().trim().toLowerCase();
    if (!term) {
      return this.items();
    }
    return this.items().filter((t) => {
      const role = t.role ?? '';
      const status = t.status ?? '';
      const code = t.employee?.employee_code ?? '';
      return `${role} ${status} ${code}`.toLowerCase().includes(term);
    });
  });

  constructor() {
    this.loadPage(null);
  }

  protected loadPage(cursor: string | null): void {
    this.loading.set(true);
    this.enrollment
      .listTeacherAssignments(cursor === null ? undefined : { cursor })
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (page: Page<TeacherAssignmentResponse>) => {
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

  protected roleLabel(t: TeacherAssignmentResponse): string {
    return ({
      primary: 'Principal',
      co_teacher: 'Co-docente',
      assistant: 'Asistente',
      substitute: 'Suplente',
    } as Record<string, string>)[t.role] ?? t.role;
  }

  protected statusLabel(t: TeacherAssignmentResponse): string {
    return ({
      active: 'Activa',
      inactive: 'Inactiva',
    } as Record<string, string>)[t.status] ?? t.status;
  }

  protected statusTone(t: TeacherAssignmentResponse): string {
    return t.status === 'active'
      ? 'bg-(--color-accent-warm-soft) text-(--color-accent-warm)'
      : 'bg-(--color-surface-sunken) text-(--color-text-muted)';
  }

  protected employeeCode(t: TeacherAssignmentResponse): string {
    return t.employee?.employee_code ?? '—';
  }

  protected workloadLabel(t: TeacherAssignmentResponse): string {
    return `${t.workload_percentage}%`;
  }

  protected validUntilLabel(t: TeacherAssignmentResponse): string {
    return t.valid_until ? `Hasta ${formatDate(t.valid_until)}` : 'Vigente';
  }
}