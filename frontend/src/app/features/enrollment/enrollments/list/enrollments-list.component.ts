import { Component, DestroyRef, computed, inject, signal } from '@angular/core';
import { RouterLink } from '@angular/router';
import {
  FormControl,
  FormGroup,
  ReactiveFormsModule,
  Validators,
} from '@angular/forms';
import { takeUntilDestroyed } from '@angular/core/rxjs-interop';

import { Role } from '@core/auth/permissions';
import { SessionService } from '@core/session/session.service';
import { DirectoryService } from '@features/directory/directory.service';
import { StudentResponse } from '@features/directory/directory.types';
import { EnrollmentService } from '@features/enrollment/enrollment.service';
import {
  CourseResponse,
  CreateEnrollmentInput,
  EnrollmentResponse,
  Page,
} from '@features/enrollment/enrollment.types';
import {
  enrollmentStatusLabel,
  enrollmentStatusTone,
  formatDate,
} from '@features/enrollment/utils/enrollment-presentation';
import { SelectComponent, SelectOption } from '@shared/select/select.component';
import { DateInputComponent } from '@shared/date-input/date-input.component';
import { TextInputComponent } from '@shared/text-input/text-input.component';
import { FormDialogComponent } from '@shared/form-dialog/form-dialog.component';

@Component({
  selector: 'stl-enrollments-list',
  imports: [
    RouterLink,
    ReactiveFormsModule,
    TextInputComponent,
    SelectComponent,
    DateInputComponent,
    FormDialogComponent,
  ],
  templateUrl: './enrollments-list.component.html',
  styleUrl: './enrollments-list.component.scss',
})
export class EnrollmentsListComponent {
  private readonly enrollment = inject(EnrollmentService);
  private readonly directory = inject(DirectoryService);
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
  protected readonly canCreate = computed(() => !this.isTeacher());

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

  // ── Estado del modal crear matrícula ──────────────────────────

  protected readonly createOpen = signal(false);
  protected readonly createSubmitting = signal(false);
  protected readonly createError = signal<string | null>(null);
  protected readonly createFormId = 'create-enrollment-form';
  protected readonly studentOptions = signal<SelectOption[]>([]);
  protected readonly courseOptions = signal<SelectOption[]>([]);

  protected readonly createForm = new FormGroup({
    student_id: new FormControl('', { nonNullable: true, validators: [Validators.required] }),
    course_id: new FormControl('', { nonNullable: true, validators: [Validators.required] }),
    school_year_id: new FormControl('', { nonNullable: true, validators: [Validators.required] }),
    enrollment_date: new FormControl('', { nonNullable: true }),
  });

  /** Map courseId → school_year_id para auto-rellenar al seleccionar curso. */
  protected readonly courseSchoolYearMap = new Map<string, string>();

  constructor() {
    this.loadHomeroomCourseIdsIfTeacher();
    this.loadPage(null);
    // Auto-rellena school_year_id cuando cambia course_id.
    this.createForm.controls.course_id.valueChanges
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe((courseId) => {
        if (courseId) {
          const syId = this.courseSchoolYearMap.get(courseId) ?? '';
          this.createForm.controls.school_year_id.setValue(syId, { emitEvent: false });
        }
      });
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

  // ── Wizard de creación ──────────────────────────────────────

  protected openCreateDialog(): void {
    this.createError.set(null);
    this.createForm.reset({
      student_id: '',
      course_id: '',
      school_year_id: '',
      enrollment_date: '',
    });
    this.loadCreateDependencies();
    this.createOpen.set(true);
  }

  /** Al cambiar el curso, autocompleta school_year_id desde el course
   * cargado en el Map (poblado en loadCreateDependencies). */
  protected onCourseSelected(courseId: string): void {
    const syId = this.courseSchoolYearMap.get(courseId) ?? '';
    this.createForm.controls.school_year_id.setValue(syId);
  }

  protected closeCreateDialog(): void {
    this.createOpen.set(false);
  }

  protected submitCreate(): void {
    if (this.createForm.invalid) {
      this.createForm.markAllAsTouched();
      return;
    }
    this.createSubmitting.set(true);
    this.createError.set(null);
    const raw = this.createForm.getRawValue();
    const input: CreateEnrollmentInput = {
      student_id: raw.student_id,
      course_id: raw.course_id,
      school_year_id: raw.school_year_id,
      enrollment_date: raw.enrollment_date || undefined,
    };
    this.enrollment
      .createEnrollment(input)
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (created) => {
          this.items.update((current) => [created, ...current]);
          this.createSubmitting.set(false);
          this.createOpen.set(false);
        },
        error: () => {
          this.createSubmitting.set(false);
          this.createError.set('No se pudo crear la matrícula.');
        },
      });
  }

  private loadCreateDependencies(): void {
    this.directory
      .listStudents({ limit: 100 })
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (page: Page<StudentResponse>) => {
          this.studentOptions.set(
            page.items.map((s) => ({
              value: s.id,
              label: `${s.person.first_names} ${s.person.last_names}${s.student_code ? ` (${s.student_code})` : ''}`,
            })),
          );
        },
      });
    this.enrollment
      .listCourses({ limit: 100 })
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (page: Page<CourseResponse>) => {
          this.courseOptions.set(
            page.items.map((c) => ({
              value: c.id,
              label: `${c.academic_level?.name ?? 'Curso'} — Sección ${c.section}${c.school_year?.name ? ` (${c.school_year.name})` : ''}`,
            })),
          );
          for (const c of page.items) {
            this.courseSchoolYearMap.set(c.id, c.school_year_id);
          }
        },
      });
  }
}
