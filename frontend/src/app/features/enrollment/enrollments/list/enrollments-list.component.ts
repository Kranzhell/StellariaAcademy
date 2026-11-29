import { Component, DestroyRef, computed, inject, signal } from '@angular/core';
import { ActivatedRoute, Router, RouterLink } from '@angular/router';
import {
  FormControl,
  FormGroup,
  FormsModule,
  ReactiveFormsModule,
  Validators,
} from '@angular/forms';
import { takeUntilDestroyed } from '@angular/core/rxjs-interop';
import {
  EMPTY,
  Subject,
  catchError,
  debounceTime,
  distinctUntilChanged,
  expand,
  forkJoin,
  map,
  of,
  reduce,
  startWith,
  switchMap,
  takeUntil,
} from 'rxjs';

import { getApiErrorMessage } from '@core/errors/api-error';
import { Permission, Role } from '@core/auth/permissions';
import { SessionService } from '@core/session/session.service';
import { personDisplayName } from '@core/utils/person-name';
import { fetchAllPages } from '@core/utils/fetch-all-pages.util';
import { AcademicCalendarService } from '@features/academic-calendar/academic-calendar.service';
import {
  AcademicLevelResponse,
  SchoolYearResponse,
  schoolYearOptionLabel,
} from '@features/academic-calendar/academic-calendar.types';
import { EnrollmentService } from '@features/enrollment/enrollment.service';
import { StudentPickerComponent } from '../student-picker/student-picker.component';
import { MiCursoComponent } from '../teacher/mi-curso.component';
import { PromoteBatchDialogComponent } from '../../promotion/promote-batch-dialog.component';
import { PromoteYearDialogComponent } from '../../promotion/promote-year-dialog.component';
import { PromoteYearResponse } from '@features/academic-calendar/academic-calendar.types';
import {
  CourseResponse,
  CreateEnrollmentInput,
  EnrollmentResponse,
  EnrollmentStatus,
  ListEnrollmentsParams,
  Page,
  PromoteBatchResponse,
} from '@features/enrollment/enrollment.types';
import {
  courseLabel,
  courseSectionText,
  enrollmentStatusLabel,
  enrollmentStatusTone,
  formatDate,
} from '@features/enrollment/utils/enrollment-presentation';
import {
  courseSelectInput,
  courseSelectOptions,
} from '@features/enrollment/utils/course-select-options';
import {
  ALLOWED_TRANSITIONS,
  QUICK_ACTIONS,
} from '@features/enrollment/utils/enrollment-transitions';
import {
  LevelRef,
  expectedLevelFor,
  levelLabel,
} from '../../utils/expected-level';
import { DateInputComponent } from '@shared/date-input/date-input.component';
import { TextInputComponent } from '@shared/text-input/text-input.component';
import { FormDialogComponent } from '@shared/form-dialog/form-dialog.component';
import { IconComponent } from '@shared/icon/icon.component';
import { SelectComponent, SelectOption } from '@shared/select/select.component';

const PAGE_SIZE = 25;
/** Catálogo del año activo para el modal; se pagina hasta agotar las páginas. */
const COURSE_PAGE_SIZE = 50;

@Component({
  selector: 'stl-enrollments-list',
  imports: [
    RouterLink,
    FormsModule,
    ReactiveFormsModule,
    TextInputComponent,
    DateInputComponent,
    FormDialogComponent,
    IconComponent,
    SelectComponent,
    StudentPickerComponent,
    MiCursoComponent,
    PromoteBatchDialogComponent,
    PromoteYearDialogComponent,
  ],
  templateUrl: './enrollments-list.component.html',
  styleUrl: './enrollments-list.component.scss',
})
export class EnrollmentsListComponent {
  private readonly enrollment = inject(EnrollmentService);
  private readonly academicCalendar = inject(AcademicCalendarService);
  private readonly session = inject(SessionService);
  private readonly route = inject(ActivatedRoute);
  private readonly router = inject(Router);
  private readonly destroyRef = inject(DestroyRef);

  /// Curso pedido por query param (`?course_id=…`) al llegar desde la ficha
  /// del curso; se preselecciona al abrir el modal de alta.
  private readonly preselectedCourseId = this.route.snapshot.queryParamMap.get('course_id');

  protected readonly items = signal<EnrollmentResponse[]>([]);
  protected readonly page = signal(1);
  protected readonly totalPages = signal(1);
  protected readonly loading = signal(false);
  protected readonly loadError = signal<string | null>(null);
  protected readonly successMessage = signal<string | null>(null);
  protected readonly searchTerm = signal('');
  protected readonly searchControl = new FormControl('', { nonNullable: true });
  /** Cancela la petición en vuelo cuando cambia la búsqueda. */
  private readonly filterChanged = new Subject<void>();

  /** El docente delega en <stl-mi-curso />: ni filtros admin ni carga admin. */
  protected readonly isTeacher = computed(() => this.session.role() === Role.Teacher);
  protected readonly canCreate = computed(() => this.session.can(Permission.EnrollmentManage));

  // ── Promoción en lote (ADR-0025) ───────────────────────────────

  private readonly selectedYearId = signal('');
  private readonly selectedCourseId = signal('');
  protected readonly promoteOpen = signal(false);
  protected readonly promoteLoading = signal(false);
  protected readonly promoteError = signal<string | null>(null);
  protected readonly promoteSource = signal<CourseResponse | null>(null);
  protected readonly promoteCandidates = signal<readonly CourseResponse[]>([]);
  protected readonly promoteEnrollments = signal<readonly EnrollmentResponse[]>([]);
  protected readonly promoteAllEnrollments = signal<readonly EnrollmentResponse[]>([]);

  /** Promoción de año completo (ADR-0027), entrada directa desde Matrículas. */
  protected readonly promoteYearOpen = signal(false);
  protected readonly promoteYearTarget = computed(
    () =>
      this.filterYears().find((year) => year.status === 'active') ??
      this.filterYears().find((year) => year.status === 'planned') ??
      null,
  );

  protected readonly selectedYear = computed(
    () => this.filterYears().find((year) => year.id === this.selectedYearId()) ?? null,
  );
  protected readonly selectedCourse = computed(
    () => this.filterCourses().find((course) => course.id === this.selectedCourseId()) ?? null,
  );
  protected readonly canPromote = computed(
    () =>
      !this.isTeacher() &&
      this.canCreate() &&
      this.selectedYear()?.status === 'closed' &&
      this.selectedCourse() !== null &&
      !this.promoteLoading(),
  );

  // ── Barra de filtros conectada al backend ─────────────────────

  protected readonly filterForm = new FormGroup({
    school_year_id: new FormControl('', { nonNullable: true }),
    course_id: new FormControl('', { nonNullable: true }),
    status: new FormControl('active', { nonNullable: true }),
  });
  /** Catálogo completo: sirve para derivar el año por defecto y restaurarlo. */
  private readonly filterYears = signal<SchoolYearResponse[]>([]);
  protected readonly filterYearOptions = signal<SelectOption[]>([]);
  protected readonly filterCourseOptions = signal<SelectOption[]>([]);
  private readonly filterCourses = signal<CourseResponse[]>([]);
  protected readonly statusOptions: readonly SelectOption[] = [
    { value: 'active', label: 'Activa' },
    { value: 'promoted', label: 'Promovida' },
    { value: 'repeating', label: 'Repite' },
    { value: 'graduated', label: 'Graduada' },
    { value: 'withdrawn', label: 'Retirada' },
    { value: 'transferred', label: 'Trasladada' },
    { value: 'cancelled', label: 'Cancelada' },
    { value: '', label: 'Todas' },
  ];

  protected readonly hasMore = computed(() => this.page() < this.totalPages());
  protected readonly isEmpty = computed(
    () =>
      this.items().length === 0 &&
      !this.loading() &&
      !this.loadError() &&
      this.searchTerm().trim().length === 0,
  );
  protected readonly hasNoMatches = computed(
    () =>
      this.searchTerm().trim().length > 0 && this.items().length === 0 && !this.loading(),
  );

  // ── Estado del modal crear matrícula ──────────────────────────

  protected readonly createOpen = signal(false);
  protected readonly createSubmitting = signal(false);
  protected readonly createError = signal<string | null>(null);
  protected readonly createFormId = 'create-enrollment-form';
  protected readonly courseOptions = signal<SelectOption[]>([]);
  private readonly createCourses = signal<CourseResponse[]>([]);
  /** Nota informativa al preseleccionar el curso esperado (ADR-0027). */
  protected readonly expectedLevelInfo = signal<string | null>(null);
  /** Aviso con confirmación cuando el curso elegido no es el esperado. */
  protected readonly expectedLevelWarning = signal<string | null>(null);
  protected readonly expectedLevelConfirmed = signal(false);
  private readonly expectedRef = signal<{
    level: LevelRef | null;
    status: string;
    fromName: string;
    section: string;
    yearName: string;
  } | null>(null);
  private autoSelectingCourse = false;
  protected readonly optionsLoading = signal(false);
  protected readonly optionsError = signal<string | null>(null);

  // ── Acciones rápidas por fila (ADR-0027) ─────────────────────────

  protected readonly quickActionOpen = signal(false);
  protected readonly quickTarget = signal<EnrollmentResponse | null>(null);
  protected readonly quickStatus = signal<EnrollmentStatus | null>(null);
  protected readonly quickSubmitting = signal(false);
  protected readonly quickError = signal<string | null>(null);
  protected readonly quickFormId = 'quick-enrollment-action-form';
  protected readonly quickReason = new FormControl('', {
    nonNullable: true,
    validators: [Validators.maxLength(500)],
  });
  protected readonly quickDate = new FormControl('', { nonNullable: true });

  // ── Cambio de sección (ADR-0027) ───────────────────────────────

  protected readonly sectionOpen = signal(false);
  protected readonly sectionTarget = signal<EnrollmentResponse | null>(null);
  protected readonly sectionCourseId = signal('');
  protected readonly sectionSubmitting = signal(false);
  protected readonly sectionError = signal<string | null>(null);
  protected readonly sectionFormId = 'change-section-form';

  protected readonly sectionOptions = computed<SelectOption[]>(() => {
    const target = this.sectionTarget();
    if (!target?.course) return [];
    const siblings = this.filterCourses().filter(
      (course) =>
        course.id !== target.course_id &&
        course.academic_level_id === target.course?.academic_level_id &&
        course.school_year_id === target.course?.school_year_id,
    );
    return courseSelectOptions(siblings.map(courseSelectInput)).map((option) => {
      const sibling = siblings.find((course) => course.id === option.value);
      const free = Math.max(
        0,
        (sibling?.max_capacity ?? 0) - (sibling?.enrolled_count ?? 0),
      );
      return {
        ...option,
        label: `${option.label} · ${free} cupos libres`,
        disabled: free === 0,
      };
    });
  });

  protected readonly createForm = new FormGroup({
    student_id: new FormControl('', { nonNullable: true, validators: [Validators.required] }),
    course_id: new FormControl('', { nonNullable: true, validators: [Validators.required] }),
    enrollment_date: new FormControl('', { nonNullable: true }),
  });

  constructor() {
    const params = this.route.snapshot.queryParamMap;
    const yearFromQuery = params.get('school_year_id') ?? '';
    const courseFromQuery = params.get('course_id') ?? '';
    const statusFromQuery = params.get('status');
    const qFromQuery = params.get('q') ?? '';
    this.filterForm.controls.school_year_id.setValue(yearFromQuery, { emitEvent: false });
    this.filterForm.controls.course_id.setValue(courseFromQuery, { emitEvent: false });
    this.selectedYearId.set(yearFromQuery);
    this.selectedCourseId.set(courseFromQuery);
    if (statusFromQuery !== null) {
      this.filterForm.controls.status.setValue(statusFromQuery, { emitEvent: false });
    }
    if (qFromQuery) {
      this.searchControl.setValue(qFromQuery, { emitEvent: false });
      this.searchTerm.set(qFromQuery);
    }

    // El docente no usa la UI admin: renderiza su propio alcance.
    if (this.isTeacher()) {
      return;
    }

    this.createForm.controls.student_id.valueChanges
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe((studentId) => this.prepareExpectedLevel(studentId));

    this.createForm.controls.course_id.valueChanges
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe((courseId) => this.validateSelectedCourse(courseId));

    this.searchControl.valueChanges
      .pipe(debounceTime(300), distinctUntilChanged(), takeUntilDestroyed(this.destroyRef))
      .subscribe((value) => {
        this.searchTerm.set(value.trim());
        this.syncQueryParams();
        this.reload();
      });

    // Cambiar el año reinicia el curso (cascada) y recarga con los nuevos filtros.
    this.filterForm.controls.school_year_id.valueChanges
      .pipe(distinctUntilChanged(), takeUntilDestroyed(this.destroyRef))
      .subscribe((yearId) => {
        this.selectedYearId.set(yearId);
        this.selectedCourseId.set('');
        this.filterForm.controls.course_id.setValue('', { emitEvent: false });
        this.filterCourseOptions.set([]);
        this.filterCourses.set([]);
        // En un año cerrado las matrículas están promovidas/egresadas: dejar
        // «Activa» dejaría la tabla vacía. Al volver a un año abierto se
        // restaura «Activa». El cambio se refleja también en la URL.
        const closed = this.filterYears().some(
          (year) => year.id === yearId && year.status === 'closed',
        );
        this.filterForm.controls.status.setValue(closed ? '' : 'active', { emitEvent: false });
        if (yearId) {
          this.loadFilterCourses(yearId);
        }
        this.syncQueryParams();
        this.reload();
      });

    this.filterForm.controls.course_id.valueChanges
      .pipe(distinctUntilChanged(), takeUntilDestroyed(this.destroyRef))
      .subscribe((courseId) => this.selectedCourseId.set(courseId));

    for (const control of [this.filterForm.controls.course_id, this.filterForm.controls.status]) {
      control.valueChanges
        .pipe(distinctUntilChanged(), takeUntilDestroyed(this.destroyRef))
        .subscribe(() => {
          this.syncQueryParams();
          this.reload();
        });
    }

    this.loadFilterYears();

    if (yearFromQuery) {
      this.loadFilterCourses(yearFromQuery);
      this.loadPage(1);
    }
  }

  /** Catálogo de años del selector (paginas completas, sin page_size fijo). */
  private loadFilterYears(): void {
    fetchAllPages((page) => this.academicCalendar.listSchoolYears({ page }))
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (years: SchoolYearResponse[]) => {
          this.filterYears.set(years);
          this.filterYearOptions.set(
            years.map((year) => ({
              value: year.id,
              label: schoolYearOptionLabel(year),
            })),
          );
          // Sin año en la URL se aplica el default una sola vez: el propio
          // valueChanges del control ya recarga la tabla y sincroniza la URL.
          if (!this.filterForm.controls.school_year_id.value) {
            this.applyDefaultYear();
          }
        },
        error: () => this.filterYearOptions.set([]),
      });
  }

  /** Activo o, en su defecto, el más reciente del catálogo ya cargado. */
  private defaultYearId(): string {
    const years = this.filterYears();
    const preferred =
      years.find((year) => year.status === 'active') ??
      [...years].sort(
        (a, b) => b.start_date.localeCompare(a.start_date) || b.code.localeCompare(a.code),
      )[0];
    return preferred?.id ?? '';
  }

  private applyDefaultYear(): void {
    const yearId = this.defaultYearId();
    if (yearId) {
      // La suscripción del control ya sincroniza la URL y recarga (una sola vez).
      this.filterForm.controls.school_year_id.setValue(yearId);
    } else {
      this.loadPage(1);
      this.syncQueryParams();
    }
  }

  /** Cursos del año para el filtro en cascada (sin page_size fijo). */
  private loadFilterCourses(schoolYearId: string): void {
    fetchAllPages((page) =>
      this.enrollment.listCourses({ school_year_id: schoolYearId, page }),
    )
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (courses) => {
          this.filterCourses.set(courses);
          this.filterCourseOptions.set(
            courses.map((course) => ({
              value: course.id,
              label: `${courseSectionText(course.academic_level?.name, course.section)} · ${course.enrolled_count ?? 0}/${course.max_capacity}`,
            })),
          );
        },
        error: () => {
          this.filterCourses.set([]);
          this.filterCourseOptions.set([]);
        },
      });
  }

  /** Espejo de los filtros en la URL (patrón `schedule-slots-list.component.ts`). */
  private syncQueryParams(): void {
    const raw = this.filterForm.getRawValue();
    void this.router.navigate([], {
      relativeTo: this.route,
      queryParams: {
        school_year_id: raw.school_year_id || null,
        course_id: raw.course_id || null,
        status: raw.status || null,
        q: this.searchTerm().trim() || null,
      },
      queryParamsHandling: 'merge',
      replaceUrl: true,
    });
  }

  /** Reinicia la paginación y descarta la primera página en vuelo. */
  private reload(): void {
    this.filterChanged.next();
    this.items.set([]);
    this.page.set(1);
    this.totalPages.set(1);
    this.loadPage(1);
  }

  protected loadPage(page: number): void {
    this.loading.set(true);
    this.loadError.set(null);
    this.enrollment
      .listEnrollments({ ...this.buildFilterParams(), page, page_size: PAGE_SIZE })
      .pipe(takeUntil(this.filterChanged), takeUntilDestroyed(this.destroyRef))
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

  /** Filtros activos en el formato que consume `GET /enrollments`. */
  private buildFilterParams(): ListEnrollmentsParams {
    const raw = this.filterForm.getRawValue();
    const q = this.searchTerm().trim();
    return {
      school_year_id: raw.school_year_id || undefined,
      course_id: raw.course_id || undefined,
      status: (raw.status || undefined) as EnrollmentStatus | undefined,
      ...(q ? { q } : {}),
    };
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

  protected clearFilters(): void {
    // El año NO se limpia: vuelve al default (activo o más reciente) y con él
    // se repuebla el selector dependiente de cursos.
    const yearId = this.defaultYearId();
    this.filterForm.controls.school_year_id.setValue(yearId, { emitEvent: false });
    this.filterForm.controls.course_id.setValue('', { emitEvent: false });
    this.filterForm.controls.status.setValue('', { emitEvent: false });
    this.searchControl.setValue('', { emitEvent: false });
    this.searchTerm.set('');
    if (yearId) {
      this.loadFilterCourses(yearId);
    } else {
      this.filterCourseOptions.set([]);
    }
    this.syncQueryParams();
    this.reload();
  }

  protected clearSearch(): void {
    this.searchControl.setValue('', { emitEvent: false });
    this.searchTerm.set('');
    this.syncQueryParams();
    this.reload();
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

  // ── Promoción en lote (ADR-0025) ──────────────────────────────

  protected openPromoteDialog(): void {
    const source = this.selectedCourse();
    if (!source || !this.canPromote()) return;
    this.promoteOpen.set(true);
    this.promoteLoading.set(true);
    this.promoteError.set(null);
    this.promoteSource.set(source);
    this.promoteCandidates.set([]);
    this.promoteEnrollments.set([]);
    this.promoteAllEnrollments.set([]);

    // La promoción solo necesita el año destino: descargar todo el histórico
    // hacía crecer el diálogo de forma lineal con los años escolares.
    const targetYearId = this.promoteYearTarget()?.id ?? source.school_year_id;
    forkJoin({
      sourceEnrollments: fetchAllPages((page) =>
        this.enrollment.listEnrollments({ course_id: source.id, page, page_size: 100 }),
      ),
      allEnrollments: fetchAllPages((page) =>
        this.enrollment.listEnrollments({
          school_year_id: targetYearId,
          page,
          page_size: 100,
        }),
      ),
      allCourses: fetchAllPages((page) =>
        this.enrollment.listCourses({ school_year_id: targetYearId, page, page_size: 100 }),
      ),
    })
      .pipe(
        takeUntilDestroyed(this.destroyRef),
        catchError((err) => {
          this.promoteLoading.set(false);
          this.promoteError.set(
            getApiErrorMessage(err, 'No se pudo preparar la promoción en lote.'),
          );
          return of({ sourceEnrollments: [], allEnrollments: [], allCourses: [] });
        }),
      )
      .subscribe(({ sourceEnrollments, allEnrollments, allCourses }) => {
        this.promoteLoading.set(false);
        this.promoteSource.set(this.filterCourses().find((c) => c.id === source.id) ?? source);
        this.promoteEnrollments.set(sourceEnrollments);
        this.promoteAllEnrollments.set(allEnrollments);
        const openYears = new Set(
          this.filterYears().filter((year) => year.status !== 'closed').map((year) => year.id),
        );
        this.promoteCandidates.set(
          allCourses.filter(
            (course) => openYears.has(course.school_year_id) && course.id !== source.id,
          ),
        );
      });
  }

  protected onPromoteOpenChange(open: boolean): void {
    if (!open) {
      this.promoteOpen.set(false);
      this.promoteError.set(null);
    }
  }

  protected onPromoted(summary: PromoteBatchResponse): void {
    this.successMessage.set(
      `Promoción completada: ${summary.created} matrículas creadas · ${summary.skipped_already_enrolled} ya matriculadas.`,
    );
    this.reload();
  }

  protected openPromoteYearDialog(): void {
    if (!this.canCreate() || !this.promoteYearTarget()) return;
    this.promoteYearOpen.set(true);
  }

  protected onPromoteYearOpenChange(open: boolean): void {
    if (!open) this.promoteYearOpen.set(false);
  }

  protected onYearPromoted(result: PromoteYearResponse): void {
    this.successMessage.set(
      `Año promovido: ${result.created} matrículas creadas · ` +
        `${result.expanded_courses.length} cupos ampliados.`,
    );
    this.reload();
  }

  protected readonly quickActions = QUICK_ACTIONS;

  protected canQuickAction(e: EnrollmentResponse, status: EnrollmentStatus): boolean {
    if (!this.canCreate()) return false;
    if (!ALLOWED_TRANSITIONS[String(e.status)]?.includes(status)) return false;
    const year = this.filterYears().find(
      (candidate) => candidate.id === (e.course?.school_year_id ?? e.school_year_id),
    );
    return year ? year.status !== 'closed' : true;
  }

  protected openQuickAction(e: EnrollmentResponse, status: EnrollmentStatus): void {
    if (!this.canQuickAction(e, status)) return;
    this.quickTarget.set(e);
    this.quickStatus.set(status);
    this.quickError.set(null);
    this.quickReason.setValue('');
    const now = new Date();
    this.quickDate.setValue(
      `${now.getFullYear()}-${String(now.getMonth() + 1).padStart(2, '0')}-${String(now.getDate()).padStart(2, '0')}`,
    );
    this.quickActionOpen.set(true);
  }

  protected closeQuickAction(): void {
    if (this.quickSubmitting()) return;
    this.quickActionOpen.set(false);
    this.quickTarget.set(null);
    this.quickStatus.set(null);
    this.quickError.set(null);
  }

  protected submitQuickAction(): void {
    const target = this.quickTarget();
    const status = this.quickStatus();
    if (!target || !status || this.quickReason.invalid) {
      this.quickReason.markAllAsTouched();
      return;
    }
    this.quickSubmitting.set(true);
    this.quickError.set(null);
    const reason = this.quickReason.value.trim();
    this.enrollment
      .updateEnrollmentStatus(target.id, {
        status,
        withdrawal_date: status === 'withdrawn' ? this.quickDate.value : undefined,
        reason: reason || undefined,
      })
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (updated) => {
          this.items.update((current) =>
            current.map((item) => (item.id === updated.id ? updated : item)),
          );
          this.successMessage.set(
            `Matrícula actualizada: ${enrollmentStatusLabel(updated.status)}.`,
          );
          this.quickSubmitting.set(false);
          this.closeQuickAction();
        },
        error: (err) => {
          this.quickSubmitting.set(false);
          this.quickError.set(
            getApiErrorMessage(err, 'No se pudo actualizar el estado de la matrícula.'),
          );
        },
      });
  }

  protected canChangeSection(e: EnrollmentResponse): boolean {
    if (!this.canCreate() || !['active', 'repeating'].includes(String(e.status))) return false;
    const year = this.filterYears().find(
      (candidate) => candidate.id === (e.course?.school_year_id ?? e.school_year_id),
    );
    if (year?.status === 'closed') return false;
    return this.filterCourses().some(
      (course) =>
        course.id !== e.course_id &&
        course.academic_level_id === e.course?.academic_level_id &&
        course.school_year_id === (e.course?.school_year_id ?? e.school_year_id),
    );
  }

  protected openSectionDialog(e: EnrollmentResponse): void {
    if (!this.canChangeSection(e)) return;
    this.sectionTarget.set(e);
    this.sectionError.set(null);
    this.sectionCourseId.set(
      this.sectionOptions().find((option) => !option.disabled)?.value ?? '',
    );
    this.sectionOpen.set(true);
  }

  protected closeSectionDialog(): void {
    if (this.sectionSubmitting()) return;
    this.sectionOpen.set(false);
    this.sectionTarget.set(null);
    this.sectionError.set(null);
  }

  protected submitSection(): void {
    const target = this.sectionTarget();
    const courseId = this.sectionCourseId();
    if (!target || !courseId) return;
    this.sectionSubmitting.set(true);
    this.sectionError.set(null);
    this.enrollment
      .changeSection(target.id, { course_id: courseId })
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (updated) => {
          this.items.update((current) =>
            current.map((item) => (item.id === updated.id ? updated : item)),
          );
          this.successMessage.set(`Sección actualizada: ${courseLabel(updated.course)}.`);
          this.sectionSubmitting.set(false);
          this.closeSectionDialog();
        },
        error: (err: unknown) => {
          this.sectionSubmitting.set(false);
          const code = (err as { error?: { error?: string } })?.error?.error;
          this.sectionError.set(
            code === 'enrollment_has_grades'
              ? 'No se puede cambiar de sección porque el estudiante ya tiene evaluaciones o notas registradas en la sección actual.'
              : getApiErrorMessage(err, 'No se pudo cambiar la sección de la matrícula.'),
          );
        },
      });
  }

  // ── Curso esperado en el alta (ADR-0027) ──────────────────────

  /**
   * Al elegir estudiante se busca su última matrícula cerrada y se
   * preselecciona el curso de su nivel esperado (misma sección o `Única`).
   * Solo se pide confirmación cuando no hay curso esperado disponible.
   */
  private prepareExpectedLevel(studentId: string): void {
    this.expectedLevelWarning.set(null);
    this.expectedLevelInfo.set(null);
    this.expectedLevelConfirmed.set(false);
    this.expectedRef.set(null);
    if (!studentId || this.createCourses().length === 0) return;

    this.enrollment
      .listEnrollments({ student_id: studentId, page: 1, page_size: 50 })
      .pipe(
        switchMap((page) => {
          const previous = page.items.find((item) =>
            ['promoted', 'repeating', 'graduated'].includes(String(item.status)),
          );
          if (!previous?.course) return of(null);
          return this.academicCalendar.listAcademicLevels().pipe(
            map((levels: AcademicLevelResponse[]) => {
              const from = levels.find(
                (level) => level.id === previous.course?.academic_level_id,
              );
              if (!from) return null;
              const expected = expectedLevelFor(
                { stage: from.stage, level_number: from.level_number },
                previous.status as 'promoted' | 'repeating' | 'graduated',
              );
              return {
                level: expected,
                status: String(previous.status),
                fromName: from.name,
                section: previous.course?.section ?? '',
                yearName: previous.course?.school_year_name ?? 'año anterior',
              };
            }),
          );
        }),
        catchError(() => of(null)),
        takeUntilDestroyed(this.destroyRef),
      )
      .subscribe((reference) => {
        if (!reference) return;
        this.expectedRef.set(reference);
        if (!reference.level) {
          this.expectedLevelWarning.set(
            `${reference.fromName} es el último nivel: este estudiante ya egresó. Selecciona el curso deseado y confirma el aviso.`,
          );
          return;
        }
        const candidates = this.createCourses().filter(
          (course) =>
            course.academic_level.stage === reference.level?.stage &&
            course.academic_level.level_number === reference.level?.level_number &&
            (course.enrolled_count ?? 0) < course.max_capacity,
        );
        const rawSection = reference.section.trim().toUpperCase();
        const chosen =
          candidates.find(
            (course) => course.section.trim().toUpperCase() === rawSection,
          ) ??
          candidates.find((course) => course.section.trim().toUpperCase() === 'U') ??
          candidates[0];
        if (!chosen) {
          this.expectedLevelWarning.set(
            `No hay cupo disponible en ${levelLabel(reference.level)}. Selecciona otro curso y confirma el aviso.`,
          );
          return;
        }
        this.autoSelectingCourse = true;
        this.createForm.controls.course_id.setValue(chosen.id);
        this.autoSelectingCourse = false;
        const reason = reference.status === 'repeating' ? 'repite' : 'promovido de';
        this.expectedLevelInfo.set(
          `Curso sugerido automáticamente: ${reason} ${reference.fromName} (${reference.yearName}). Puedes cambiarlo si lo necesitas.`,
        );
      });
  }

  /** Solo advierte cuando el usuario se aparta del nivel esperado. */
  private validateSelectedCourse(courseId: string): void {
    if (this.autoSelectingCourse || !courseId) return;
    const reference = this.expectedRef();
    if (!reference) return;
    const selected = this.createCourses().find((course) => course.id === courseId);
    if (!selected) return;
    if (!reference.level) {
      this.expectedLevelWarning.set(
        `Este estudiante ya egresó de ${reference.fromName}. Confirma si deseas matricularlo de todos modos.`,
      );
      return;
    }
    if (
      selected.academic_level.stage !== reference.level.stage ||
      selected.academic_level.level_number !== reference.level.level_number
    ) {
      this.expectedLevelInfo.set(null);
      this.expectedLevelWarning.set(
        `El nivel esperado según su última matrícula cerrada es ${levelLabel(reference.level)}, pero elegiste ${selected.academic_level?.name ?? 'otro curso'}. ¿Deseas continuar de todos modos?`,
      );
      this.expectedLevelConfirmed.set(false);
      return;
    }
    this.expectedLevelWarning.set(null);
    this.expectedLevelConfirmed.set(false);
  }

  protected openCreateDialog(): void {
    this.createError.set(null);
    this.expectedLevelWarning.set(null);
    this.expectedLevelInfo.set(null);
    this.expectedLevelConfirmed.set(false);
    this.expectedRef.set(null);
    this.createForm.reset({
      student_id: '',
      course_id: '',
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
    if (this.expectedLevelWarning() && !this.expectedLevelConfirmed()) {
      this.createError.set('Confirma el aviso de nivel esperado antes de guardar.');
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

  /**
   * Carga el año activo y sus cursos. El buscador de estudiantes hace su propia
   * petición (`GET /students?q=`) con debounce; aquí solo se prepara el
   * selector de cursos, que queda acotado al año escolar vigente.
   */
  private loadCreateDependencies(): void {
    this.optionsLoading.set(true);
    this.optionsError.set(null);
    this.courseOptions.set([]);

    this.academicCalendar
      .listSchoolYears({ status: 'active', page: 1, page_size: 10 })
      .pipe(
        switchMap((page) => {
          const activeYear = page.items[0];
          if (!activeYear) {
            this.optionsError.set(
              'No hay un año escolar activo. Activa uno en Calendario académico antes de matricular.',
            );
            this.optionsLoading.set(false);
            return EMPTY;
          }
          return this.fetchCoursesForYear(activeYear.id);
        }),
        catchError((err) => {
          this.optionsError.set(
            getApiErrorMessage(err, 'No se pudieron cargar los cursos del año escolar activo.'),
          );
          this.optionsLoading.set(false);
          return EMPTY;
        }),
        takeUntilDestroyed(this.destroyRef),
      )
      .subscribe((courses) => {
        const options: SelectOption[] = courseSelectOptions(
          courses.map(courseSelectInput),
        ).map((option) => {
          const course = courses.find((item) => item.id === option.value);
          const enrolled = course?.enrolled_count ?? 0;
          return {
            ...option,
            label: `${option.label} · ${enrolled}/${course?.max_capacity ?? 0} cupos`,
            disabled: enrolled >= (course?.max_capacity ?? 0),
          };
        });
        this.courseOptions.set(options);
        this.createCourses.set(courses);
        // El query param solo manda si el curso existe en el año activo y
        // todavía tiene cupo; en caso contrario se limpia.
        const preselected = this.preselectedCourseId;
        this.createForm.controls.course_id.setValue(
          preselected && options.some((option) => option.value === preselected && !option.disabled)
            ? preselected
            : '',
        );
        this.optionsLoading.set(false);
        const studentId = this.createForm.controls.student_id.value;
        if (studentId) {
          this.prepareExpectedLevel(studentId);
        }
      });
  }

  private fetchCoursesForYear(schoolYearId: string) {
    return this.enrollment
      .listCourses({ school_year_id: schoolYearId, page: 1, page_size: COURSE_PAGE_SIZE })
      .pipe(
        expand((page) =>
          page.page < page.total_pages
            ? this.enrollment.listCourses({
                school_year_id: schoolYearId,
                page: page.page + 1,
                page_size: COURSE_PAGE_SIZE,
              })
            : EMPTY,
        ),
        reduce((all: CourseResponse[], page: Page<CourseResponse>) => [...all, ...page.items], []),
      );
  }
}
