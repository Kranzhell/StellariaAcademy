import { Component, DestroyRef, computed, inject, signal } from '@angular/core';
import { ActivatedRoute, RouterLink, RouterLinkActive } from '@angular/router';
import {
  FormControl,
  FormGroup,
  ReactiveFormsModule,
  Validators,
} from '@angular/forms';
import { takeUntilDestroyed } from '@angular/core/rxjs-interop';

import { getApiErrorMessage } from '@core/errors/api-error';
import { Permission, Role } from '@core/auth/permissions';
import { SessionService } from '@core/session/session.service';
import { personDisplayName } from '@core/utils/person-name';
import { DirectoryService } from '@features/directory/directory.service';
import { EnrollmentService } from '@features/enrollment/enrollment.service';
import {
  CourseResponse,
  CreateEnrollmentInput,
  EnrollmentResponse,
  Page,
} from '@features/enrollment/enrollment.types';
import {
  courseLabel,
  enrollmentStatusLabel,
  enrollmentStatusTone,
  formatDate,
} from '@features/enrollment/utils/enrollment-presentation';
import { SelectComponent, SelectOption } from '@shared/select/select.component';
import { DateInputComponent } from '@shared/date-input/date-input.component';
import { TextInputComponent } from '@shared/text-input/text-input.component';
import { FormDialogComponent } from '@shared/form-dialog/form-dialog.component';

const PAGE_SIZE = 25;

@Component({
  selector: 'stl-enrollments-list',
  imports: [
    RouterLink,
    RouterLinkActive,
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
  private readonly route = inject(ActivatedRoute);
  private readonly destroyRef = inject(DestroyRef);

  /// Curso pedido por query param (`?course_id=…`) al llegar desde la ficha
  /// del curso; se preselecciona al abrir el modal de alta.
  private readonly preselectedCourseId = this.route.snapshot.queryParamMap.get('course_id');

  /// Lista cruda de cursos homeroom del docente (para el filtro client-side).
  /// Se carga al entrar y se cachea mientras el componente vive.
  protected readonly myHomeroomCourseIds = signal<Set<string> | null>(null);

  /// Mientras el docente resuelve sus cursos homeroom no se muestran matrículas
  /// ajenas (evita el flash de "todas" antes del filtro).
  protected readonly homeroomPending = computed(
    () => this.isTeacher() && this.myHomeroomCourseIds() === null,
  );

  protected readonly items = signal<EnrollmentResponse[]>([]);
  protected readonly page = signal(1);
  protected readonly totalPages = signal(1);
  protected readonly loading = signal(false);
  protected readonly loadError = signal<string | null>(null);
  protected readonly searchTerm = signal('');
  protected readonly searchControl = new FormControl('', { nonNullable: true });

  protected readonly isTeacher = computed(() => this.session.role() === Role.Teacher);
  protected readonly canCreate = computed(() => this.session.can(Permission.EnrollmentManage));

  /** Filtra client-side: si el rol es Teacher, deja solo las matrículas
   * cuyo `course_id` está en `myHomeroomCourseIds` (los cursos donde el
   * docente es guía). Mientras se resuelven, no muestra nada ajeno. */
  protected readonly filtered = computed(() => {
    const ids = this.myHomeroomCourseIds();
    if (this.homeroomPending()) {
      return [];
    }
    const base = ids !== null ? this.items().filter((e) => ids.has(e.course_id)) : this.items();

    const term = this.searchTerm().trim().toLowerCase();
    if (!term) {
      return base;
    }
    return base.filter((e) => {
      const haystack = [
        this.studentName(e),
        e.student?.student_code ?? '',
        this.courseLabel(e),
        e.course?.school_year_name ?? '',
        enrollmentStatusLabel(e.status),
      ]
        .join(' ')
        .toLowerCase();
      return haystack.includes(term);
    });
  });

  protected readonly hasMore = computed(() => this.page() < this.totalPages());
  protected readonly isEmpty = computed(
    () =>
      this.items().length === 0 &&
      !this.loading() &&
      !this.loadError() &&
      !this.homeroomPending(),
  );
  protected readonly hasNoMatches = computed(
    () =>
      !this.homeroomPending() &&
      this.searchTerm().trim().length > 0 &&
      this.filtered().length === 0,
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
    enrollment_date: new FormControl('', { nonNullable: true }),
  });

  constructor() {
    this.searchControl.valueChanges
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe((value) => {
        this.searchTerm.set(value);
      });

    this.loadHomeroomCourseIdsIfTeacher();
    this.loadPage(1);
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
      .listCourses({ page: 1, page_size: 100, homeroom_teacher_id: employeeId })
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

  protected loadPage(page: number): void {
    this.loading.set(true);
    this.loadError.set(null);
    this.enrollment
      .listEnrollments({ page, page_size: PAGE_SIZE })
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (result: Page<EnrollmentResponse>) => {
          this.items.update((current) =>
            page === 1 ? result.items : [...current, ...result.items],
          );
          this.page.set(result.page);
          this.totalPages.set(result.total_pages);
          this.loading.set(false);
        },
        error: (err) => {
          this.loadError.set(getApiErrorMessage(err, 'No se pudieron cargar las matrículas.'));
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

  protected studentCode(e: EnrollmentResponse): string {
    return e.student?.student_code ?? '—';
  }

  protected studentName(e: EnrollmentResponse): string {
    return personDisplayName(
      e.student?.first_names,
      e.student?.last_names,
      e.student?.student_code ?? 'Estudiante',
    );
  }

  protected courseLabel(e: EnrollmentResponse): string {
    return courseLabel(e.course);
  }

  protected schoolYearLabel(e: EnrollmentResponse): string {
    return e.course?.school_year_name ?? '—';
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
      course_id: this.preselectedCourseId ?? '',
      enrollment_date: '',
    });
    this.loadCreateDependencies();
    this.createOpen.set(true);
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
        error: (err) => {
          this.createSubmitting.set(false);
          this.createError.set(getApiErrorMessage(err, 'No se pudo crear la matrícula.'));
        },
      });
  }

  private loadCreateDependencies(): void {
    this.directory
      .listStudents({ page: 1, page_size: 100 })
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (page) => {
          this.studentOptions.set(
            page.items.map((s) => ({
              value: s.id,
              label: `${s.person.first_names} ${s.person.last_names}${s.student_code ? ` (${s.student_code})` : ''}`,
            })),
          );
        },
      });
    this.enrollment
      .listCourses({ page: 1, page_size: 100 })
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (page: Page<CourseResponse>) => {
          this.courseOptions.set(
            page.items.map((c) => ({
              value: c.id,
              label: `${c.academic_level?.name ?? 'Curso'} — Sección ${c.section} · Cap. ${c.max_capacity}${c.school_year?.name ? ` (${c.school_year.name})` : ''}`,
            })),
          );
        },
      });
  }
}
