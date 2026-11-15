import { Component, DestroyRef, computed, inject, signal } from '@angular/core';
import { RouterLink, RouterLinkActive } from '@angular/router';
import { FormControl, ReactiveFormsModule } from '@angular/forms';
import { takeUntilDestroyed } from '@angular/core/rxjs-interop';

import { getApiErrorMessage } from '@core/errors/api-error';
import { personDisplayName } from '@core/utils/person-name';
import { EnrollmentService } from '@features/enrollment/enrollment.service';
import { Page, TeacherAssignmentResponse } from '@features/enrollment/enrollment.types';
import {
  courseLabel,
  formatDate,
} from '@features/enrollment/utils/enrollment-presentation';
import { TextInputComponent } from '@shared/text-input/text-input.component';

const PAGE_SIZE = 25;

@Component({
  selector: 'stl-teacher-assignments-list',
  imports: [RouterLink, RouterLinkActive, ReactiveFormsModule, TextInputComponent],
  templateUrl: './teacher-assignments-list.component.html',
  styleUrl: './teacher-assignments-list.component.scss',
})
export class TeacherAssignmentsListComponent {
  private readonly enrollment = inject(EnrollmentService);
  private readonly destroyRef = inject(DestroyRef);

  protected readonly items = signal<TeacherAssignmentResponse[]>([]);
  protected readonly page = signal(1);
  protected readonly totalPages = signal(1);
  protected readonly loading = signal(false);
  protected readonly loadError = signal<string | null>(null);
  protected readonly searchTerm = signal('');
  protected readonly searchControl = new FormControl('', { nonNullable: true });

  protected readonly hasMore = computed(() => this.page() < this.totalPages());
  protected readonly isEmpty = computed(() => this.items().length === 0 && !this.loading() && !this.loadError());
  protected readonly hasNoMatches = computed(
    () => this.searchTerm().trim().length > 0 && this.filtered().length === 0,
  );

  /** Filtra client-side por etiquetas en español, nombres y códigos. */
  protected readonly filtered = computed(() => {
    const term = this.searchTerm().trim().toLowerCase();
    if (!term) {
      return this.items();
    }
    return this.items().filter((t) => {
      const haystack = [
        this.teacherName(t),
        t.employee?.employee_code ?? '',
        this.roleLabel(t),
        this.statusLabel(t),
        t.course_subject?.subject_name ?? '',
        courseLabel(t.course_subject?.course),
      ]
        .join(' ')
        .toLowerCase();
      return haystack.includes(term);
    });
  });

  constructor() {
    this.searchControl.valueChanges
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe((value) => {
        this.searchTerm.set(value);
      });

    this.loadPage(1);
  }

  protected loadPage(page: number): void {
    this.loading.set(true);
    this.loadError.set(null);
    this.enrollment
      .listTeacherAssignments({ page, page_size: PAGE_SIZE })
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (result: Page<TeacherAssignmentResponse>) => {
          this.items.update((current) =>
            page === 1 ? result.items : [...current, ...result.items],
          );
          this.page.set(result.page);
          this.totalPages.set(result.total_pages);
          this.loading.set(false);
        },
        error: (err) => {
          this.loadError.set(getApiErrorMessage(err, 'No se pudieron cargar las asignaciones.'));
          this.loading.set(false);
        },
      });
  }
  protected retryLoad(): void {
    this.loadError.set(null);
    this.loadPage(1);
  }


  protected loadMore(): void {
    if (this.hasMore() && !this.loading()) {
      this.loadPage(this.page() + 1);
    }
  }

  protected clearSearch(): void {
    this.searchControl.setValue('');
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

  protected teacherName(t: TeacherAssignmentResponse): string {
    return personDisplayName(
      t.employee?.first_names,
      t.employee?.last_names,
      t.employee?.employee_code ?? 'Docente sin nombre',
    );
  }

  protected subjectLabel(t: TeacherAssignmentResponse): string {
    return t.course_subject?.subject_name ?? 'Materia';
  }

  protected courseLabel(t: TeacherAssignmentResponse): string {
    return courseLabel(t.course_subject?.course);
  }

  protected workloadLabel(t: TeacherAssignmentResponse): string {
    return `${t.workload_percentage}%`;
  }

  protected validUntilLabel(t: TeacherAssignmentResponse): string {
    return t.valid_until ? `Hasta ${formatDate(t.valid_until)}` : 'Vigente';
  }
}