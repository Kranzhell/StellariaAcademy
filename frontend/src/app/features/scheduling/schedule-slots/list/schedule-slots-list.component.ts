import { Component, DestroyRef, computed, inject, signal } from '@angular/core';
import { ActivatedRoute, Router, RouterLink } from '@angular/router';
import {
  FormControl,
  FormGroup,
  ReactiveFormsModule,
  Validators,
} from '@angular/forms';
import { takeUntilDestroyed } from '@angular/core/rxjs-interop';
import { debounceTime, distinctUntilChanged } from 'rxjs';

import { Permission, Role } from '@core/auth/permissions';
import { getApiErrorCode, getApiErrorMessage } from '@core/errors/api-error';
import { SessionService } from '@core/session/session.service';
import { fetchAllPages } from '@core/utils/fetch-all-pages.util';
import { timeOrderValidator } from '@core/validators/form.validators';
import { personDisplayName } from '@core/utils/person-name';
import { AcademicCalendarService } from '@features/academic-calendar/academic-calendar.service';
import { SchoolYearResponse } from '@features/academic-calendar/academic-calendar.types';
import {
  CourseResponse,
  CourseSubjectResponse,
  TeacherAssignmentResponse,
} from '@features/enrollment/enrollment.types';
import { EnrollmentService } from '@features/enrollment/enrollment.service';
import { SchedulingService } from '@features/scheduling/scheduling.service';
import {
  CreateScheduleSlotInput,
  DAY_OF_WEEK_LABEL,
  ListScheduleSlotsParams,
  Page,
  ScheduleSlotResponse,
  scheduleOverlapCopy,
} from '@features/scheduling/scheduling.types';
import {
  dayOfWeekLabel,
  isValidTimeRange,
  slotCourseLabel,
  slotSubjectLabel,
  slotTeacherLabel,
  timeLabel as formatTime,
  toApiTime,
} from '@features/scheduling/utils/scheduling-presentation';
import { MiHorarioComponent } from '../teacher/mi-horario.component';
import { FormDialogComponent } from '@shared/form-dialog/form-dialog.component';
import { SelectComponent, SelectOption } from '@shared/select/select.component';
import { TextInputComponent } from '@shared/text-input/text-input.component';
import { IconComponent } from '@shared/icon/icon.component';

const PAGE_SIZE = 25;
/** 40 páginas × 25 bloques = 1000 bloques; tope defensivo de la grilla. */
const GRID_MAX_PAGES = 40;
const NO_TEACHER_WARNING =
  'Asigne el docente en Matrícula › Asignaciones antes de crear el bloque.';

const DAY_OF_WEEK_OPTIONS: ReadonlyArray<SelectOption> = [1, 2, 3, 4, 5, 6, 7].map((day) => ({
  value: String(day),
  label: DAY_OF_WEEK_LABEL[day],
}));

@Component({
  selector: 'stl-schedule-slots-list',
  imports: [
    RouterLink,
    ReactiveFormsModule,
    TextInputComponent,
    SelectComponent,
    FormDialogComponent,
    MiHorarioComponent,
    IconComponent,
  ],
  templateUrl: './schedule-slots-list.component.html',
  styleUrl: './schedule-slots-list.component.scss',
})
export class ScheduleSlotsListComponent {
  private readonly scheduling = inject(SchedulingService);
  private readonly academicCalendar = inject(AcademicCalendarService);
  private readonly enrollment = inject(EnrollmentService);
  private readonly route = inject(ActivatedRoute);
  private readonly router = inject(Router);
  private readonly destroyRef = inject(DestroyRef);
  private readonly session = inject(SessionService);

  /** El docente no usa la UI admin: renderiza su propio alcance. */
  protected readonly isTeacher = computed(() => this.session.role() === Role.Teacher);
  protected readonly canManage = computed(() => this.session.can(Permission.ScheduleManage));

  protected readonly items = signal<ScheduleSlotResponse[]>([]);
  protected readonly page = signal(1);
  protected readonly totalPages = signal(0);
  protected readonly loading = signal(false);
  protected readonly loadError = signal<string | null>(null);
  protected readonly searchTerm = signal('');
  protected readonly searchControl = new FormControl('', { nonNullable: true });

  /** Grilla semanal por curso; la lista es una vista secundaria. */
  protected readonly viewMode = signal<'list' | 'grid'>('grid');
  protected readonly gridDays = [1, 2, 3, 4, 5].map((day) => ({
    value: day,
    label: DAY_OF_WEEK_LABEL[day],
  }));

  protected readonly filterForm = new FormGroup({
    school_year_id: new FormControl('', { nonNullable: true }),
    course_id: new FormControl('', { nonNullable: true }),
  });
  private readonly filterYears = signal<SchoolYearResponse[]>([]);
  protected readonly filterSchoolYearOptions = signal<SelectOption[]>([]);
  protected readonly filterCourseOptions = signal<SelectOption[]>([]);

  protected readonly hasMore = computed(() => this.page() < this.totalPages());
  protected readonly isEmpty = computed(
    () => this.items().length === 0 && !this.loading() && !this.loadError(),
  );

  /** Filas de la grilla: franja horaria × Lunes–Viernes del curso elegido. */
  protected readonly gridRows = computed(() => {
    const slots = this.items().filter((slot) => slot.day_of_week <= 5);
    const times = [...new Set(slots.map((slot) => formatTime(slot.starts_at)))].sort();
    return times.map((time) => ({
      time,
      cells: this.gridDays.map((day) =>
        slots.filter(
          (slot) => slot.day_of_week === day.value && formatTime(slot.starts_at) === time,
        ),
      ),
    }));
  });

  // ── Modal crear: solo materia, día y franja (+ curso si no hay filtro) ───

  protected readonly createOpen = signal(false);
  protected readonly createSubmitting = signal(false);
  protected readonly createError = signal<string | null>(null);
  protected readonly timeRangeError = signal<string | null>(null);
  protected readonly createFormId = 'create-schedule-slot-form';
  protected readonly dayOfWeekOptions = DAY_OF_WEEK_OPTIONS;
  protected readonly createCourseFromFilter = signal(false);
  protected readonly assignedTeacherLabel = signal<string | null>(null);
  protected readonly noTeacherWarning = signal<string | null>(null);

  protected readonly courseOptions = signal<SelectOption[]>([]);
  protected readonly courseSubjectOptions = signal<SelectOption[]>([]);
  /** Fallo de carga de las materias del curso elegido en el modal. */
  protected readonly courseSubjectLoadError = signal<string | null>(null);
  /** Curso vigente en el modal, espejo reactivo del FormControl. */
  protected readonly createCourseId = signal('');
  /** Texto de ayuda coherente con el estado real del selector de materias. */
  protected readonly courseSubjectHelper = computed(() => {
    const error = this.courseSubjectLoadError();
    if (error) return error;
    if (!this.createCourseId()) {
      return 'Selecciona primero un curso para cargar sus materias.';
    }
    if (this.courseSubjectOptions().length === 0) {
      return 'Este curso no tiene materias activas.';
    }
    return 'Selecciona la materia del bloque horario.';
  });
  /** Identificador de petición: descarta respuestas tardías de un curso anterior. */
  private subjectRequestId = 0;

  protected readonly createForm = new FormGroup({
    course_id: new FormControl('', { nonNullable: true, validators: [Validators.required] }),
    course_subject_id: new FormControl('', {
      nonNullable: true,
      validators: [Validators.required],
    }),
    day_of_week: new FormControl<string>('1', {
      nonNullable: true,
      validators: [Validators.required],
    }),
    starts_at: new FormControl('08:00', { nonNullable: true, validators: [Validators.required] }),
    ends_at: new FormControl('09:00', {
      nonNullable: true,
      validators: [Validators.required, timeOrderValidator('starts_at')],
    }),
  });

  constructor() {
    const params = this.route.snapshot.queryParamMap;
    for (const name of ['school_year_id', 'course_id'] as const) {
      const value = params.get(name);
      if (value) {
        this.filterForm.controls[name].setValue(value, { emitEvent: false });
      }
    }
    const view = params.get('view');
    if (view === 'grid' || view === 'list') {
      this.viewMode.set(view);
    }
    if (this.filterForm.controls.course_id.value) {
      this.viewMode.set('grid');
    }
    const q = params.get('q') ?? '';
    if (q) {
      this.searchControl.setValue(q, { emitEvent: false });
      this.searchTerm.set(q);
    }

    // El docente delega en <stl-mi-horario />: ni subscriptions ni cargas admin.
    if (this.isTeacher()) {
      return;
    }

    this.searchControl.valueChanges
      .pipe(debounceTime(300), distinctUntilChanged(), takeUntilDestroyed(this.destroyRef))
      .subscribe((value) => {
        this.searchTerm.set(value.trim());
        this.syncQueryParams();
        this.reload();
      });

    this.filterForm.controls.school_year_id.valueChanges
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe((yearId) => {
        this.filterForm.controls.course_id.setValue('', { emitEvent: false });
        this.filterCourseOptions.set([]);
        if (yearId) {
          this.loadCoursesForFilter(yearId);
        }
        this.reload();
      });

    this.filterForm.controls.course_id.valueChanges
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe((courseId) => {
        if (courseId) {
          this.viewMode.set('grid');
        }
        this.syncQueryParams();
        this.reload();
      });

    // El curso puede venir precargado del filtro o cambiar dentro del modal:
    // ambas rutas pasan por aquí, así que las materias nunca quedan desactualizadas.
    this.createForm.controls.course_id.valueChanges
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe((courseId) => this.selectCreateCourse(courseId));

    this.createForm.controls.course_subject_id.valueChanges
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe((courseSubjectId) => {
        this.assignedTeacherLabel.set(null);
        this.noTeacherWarning.set(null);
        if (courseSubjectId) {
          this.loadAssignedTeacher(courseSubjectId);
        }
      });

    this.loadFilterDependencies();
  }

  /** Reinicia la paginación y recarga desde la primera página. */
  private reload(): void {
    this.items.set([]);
    this.page.set(1);
    this.totalPages.set(0);
    this.loadPage(1);
  }

  protected loadPage(page: number): void {
    this.loading.set(true);
    this.loadError.set(null);
    const filters = this.buildFilterParams();

    if (this.viewMode() === 'grid') {
      fetchAllPages<ScheduleSlotResponse>(
        (p) => this.scheduling.listScheduleSlots({ ...filters, page: p, page_size: PAGE_SIZE }),
        GRID_MAX_PAGES,
      )
        .pipe(takeUntilDestroyed(this.destroyRef))
        .subscribe({
          next: (all) => {
            this.items.set(all);
            this.page.set(1);
            this.totalPages.set(1);
            this.loading.set(false);
          },
          error: (err) => {
            this.loadError.set(getApiErrorMessage(err, 'No se pudieron cargar los bloques horarios.'));
            this.loading.set(false);
          },
        });
      return;
    }

    this.scheduling
      .listScheduleSlots({ ...filters, page, page_size: PAGE_SIZE })
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (result: Page<ScheduleSlotResponse>) => {
          this.items.update((current) =>
            page === 1 ? result.items : [...current, ...result.items],
          );
          this.page.set(result.page);
          this.totalPages.set(result.total_pages);
          this.loading.set(false);
        },
        error: (err) => {
          this.loadError.set(getApiErrorMessage(err, 'No se pudieron cargar los bloques horarios.'));
          this.loading.set(false);
        },
      });
  }

  private buildFilterParams(): ListScheduleSlotsParams {
    const raw = this.filterForm.getRawValue();
    const q = this.searchTerm().trim();
    return {
      school_year_id: raw.school_year_id || undefined,
      course_id: raw.course_id || undefined,
      ...(q ? { q } : {}),
    };
  }

  private syncQueryParams(): void {
    void this.router.navigate([], {
      relativeTo: this.route,
      queryParams: {
        school_year_id: this.filterForm.controls.school_year_id.value || null,
        course_id: this.filterForm.controls.course_id.value || null,
        view: this.viewMode(),
        q: this.searchTerm().trim() || null,
      },
      queryParamsHandling: 'merge',
      replaceUrl: true,
    });
  }

  protected toggleView(mode: 'list' | 'grid'): void {
    if (this.viewMode() === mode) {
      return;
    }
    this.viewMode.set(mode);
    this.syncQueryParams();
    this.reload();
  }

  protected clearFilters(): void {
    const yearId = this.defaultYearId();
    this.filterForm.reset(
      { school_year_id: yearId, course_id: '' },
      { emitEvent: false },
    );
    this.filterCourseOptions.set([]);
    if (yearId) {
      this.loadCoursesForFilter(yearId);
    }
    this.viewMode.set('grid');
    this.syncQueryParams();
    this.reload();
  }

  private loadFilterDependencies(): void {
    fetchAllPages((page) => this.academicCalendar.listSchoolYears({ page, page_size: PAGE_SIZE }))
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (years: SchoolYearResponse[]) => {
          this.filterYears.set(years);
          this.filterSchoolYearOptions.set(years.map((year) => ({ value: year.id, label: year.name })));
          if (!this.filterForm.controls.school_year_id.value) {
            this.applyDefaultYear();
          } else {
            this.loadCoursesForFilter(this.filterForm.controls.school_year_id.value);
          }
        },
      });
  }

  private defaultYearId(): string {
    return this.filterYears().find((year) => year.status === 'active')?.id ?? '';
  }

  private applyDefaultYear(): void {
    const yearId = this.defaultYearId();
    if (!yearId) {
      this.reload();
      return;
    }
    // No se emite el cambio para no borrar un ?course_id restaurado de la URL.
    this.filterForm.controls.school_year_id.setValue(yearId, { emitEvent: false });
    this.loadCoursesForFilter(yearId);
    this.reload();
  }

  private loadCoursesForFilter(schoolYearId: string): void {
    fetchAllPages<CourseResponse>(
      (page) =>
        this.enrollment.listCourses({ school_year_id: schoolYearId, page, page_size: PAGE_SIZE }),
    )
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (courses) => {
          this.filterCourseOptions.set(courses.map((course) => ({ value: course.id, label: this.courseLabelOf(course) })));
        },
      });
  }

  protected retryLoad(): void {
    this.reload();
  }

  protected loadMore(): void {
    this.loadPage(this.page() + 1);
  }

  protected clearSearch(): void {
    this.searchControl.setValue('');
    this.searchTerm.set('');
  }

  private courseLabelOf(course: CourseResponse): string {
    return `${course.academic_level?.name ?? 'Curso'} · Sección ${course.section}`;
  }

  protected slotLabel(s: ScheduleSlotResponse): string {
    return `${dayOfWeekLabel(s.day_of_week)} · ${formatTime(s.starts_at)}–${formatTime(s.ends_at)}`;
  }

  protected timeLabel(value: string | null | undefined): string {
    return formatTime(value);
  }

  protected dayOfWeekLabelInline(s: ScheduleSlotResponse): string {
    return DAY_OF_WEEK_LABEL[s.day_of_week] ?? String(s.day_of_week);
  }

  protected courseLabel(s: ScheduleSlotResponse): string {
    return slotCourseLabel(s);
  }

  protected subjectLabel(s: ScheduleSlotResponse): string {
    return slotSubjectLabel(s);
  }

  protected teacherLabel(s: ScheduleSlotResponse): string {
    return slotTeacherLabel(s);
  }

  // ── Crear bloque ──────────────────────────────────────────────────────────

  /** Limpia la materia previa y carga las del curso, descartando respuestas tardías. */
  private selectCreateCourse(courseId: string): void {
    const requestId = ++this.subjectRequestId;
    this.createCourseId.set(courseId);
    this.courseSubjectOptions.set([]);
    this.courseSubjectLoadError.set(null);
    this.assignedTeacherLabel.set(null);
    this.noTeacherWarning.set(null);
    // Sin emitEvent: el cambio de curso ya invalidó la materia y su docente.
    this.createForm.controls.course_subject_id.setValue('', { emitEvent: false });
    if (courseId) {
      this.loadCourseSubjects(courseId, requestId);
    }
  }

  protected openCreateDialog(): void {
    this.createError.set(null);
    this.timeRangeError.set(null);
    const courseFromFilter = this.filterForm.controls.course_id.value;
    this.createCourseFromFilter.set(!!courseFromFilter);
    // El reset emite: course_id dispara selectCreateCourse() y carga las materias
    // tanto si el curso viene del filtro como si se elige dentro del modal.
    this.createForm.reset({
      course_id: courseFromFilter,
      course_subject_id: '',
      day_of_week: '1',
      starts_at: '08:00',
      ends_at: '09:00',
    });
    const yearId = this.filterForm.controls.school_year_id.value;
    if (yearId) {
      this.loadCoursesForCreate(yearId);
    }
    this.createOpen.set(true);
  }

  protected closeCreateDialog(): void {
    this.createOpen.set(false);
  }

  private validateTimeRange(): boolean {
    const raw = this.createForm.getRawValue();
    if (isValidTimeRange(raw.starts_at, raw.ends_at)) {
      this.timeRangeError.set(null);
      return true;
    }
    this.timeRangeError.set('La hora de fin debe ser posterior a la hora de inicio.');
    this.createForm.controls.starts_at.markAsTouched();
    this.createForm.controls.ends_at.markAsTouched();
    return false;
  }

  protected submitCreate(): void {
    if (this.createForm.invalid) {
      this.createForm.markAllAsTouched();
      return;
    }
    if (!this.validateTimeRange()) {
      return;
    }
    // El botón sigue habilitado: el aviso inline explica por qué no se envía.
    if (!this.assignedTeacherLabel()) {
      this.createError.set(this.noTeacherWarning() ?? NO_TEACHER_WARNING);
      return;
    }
    this.createSubmitting.set(true);
    this.createError.set(null);
    const raw = this.createForm.getRawValue();
    const input: CreateScheduleSlotInput = {
      course_id: raw.course_id,
      course_subject_id: raw.course_subject_id,
      day_of_week: Number(raw.day_of_week),
      starts_at: toApiTime(raw.starts_at),
      ends_at: toApiTime(raw.ends_at),
    };
    this.scheduling
      .createScheduleSlot(input)
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (created) => {
          this.items.update((current) => [created, ...current]);
          this.createSubmitting.set(false);
          this.createOpen.set(false);
        },
        error: (err) => {
          this.createSubmitting.set(false);
          const code = getApiErrorCode(err);
          this.createError.set(code ? scheduleOverlapCopy(code) : 'No se pudo crear el bloque horario.');
        },
      });
  }

  private loadCoursesForCreate(schoolYearId: string): void {
    fetchAllPages<CourseResponse>(
      (page) =>
        this.enrollment.listCourses({ school_year_id: schoolYearId, page, page_size: PAGE_SIZE }),
    )
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (courses) => {
          this.courseOptions.set(courses.map((course) => ({ value: course.id, label: this.courseLabelOf(course) })));
        },
      });
  }

  private loadCourseSubjects(courseId: string, requestId: number): void {
    fetchAllPages<CourseSubjectResponse>(
      (page) => this.enrollment.listCourseSubjects(courseId, { page, page_size: PAGE_SIZE }),
    )
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (courseSubjects) => {
          if (requestId !== this.subjectRequestId) return;
          this.courseSubjectOptions.set(
            courseSubjects.map((cs) => ({
              value: cs.id,
              label: cs.subject?.name ?? 'Materia',
            })),
          );
          this.courseSubjectLoadError.set(null);
        },
        error: (err) => {
          if (requestId !== this.subjectRequestId) return;
          this.courseSubjectOptions.set([]);
          this.courseSubjectLoadError.set(
            getApiErrorMessage(err, 'No se pudieron cargar las materias del curso.'),
          );
        },
      });
  }

  /** Muestra quién enseña la materia; el usuario nunca elige la asignación. */
  private loadAssignedTeacher(courseSubjectId: string): void {
    fetchAllPages<TeacherAssignmentResponse>(
      (page) =>
        this.enrollment.listTeacherAssignments({
          course_subject_id: courseSubjectId,
          page,
          page_size: PAGE_SIZE,
        }),
    )
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (assignments) => {
          const active = assignments.find(
            (assignment) => assignment.status === 'active' && assignment.role === 'primary',
          );
          if (active?.employee) {
            this.assignedTeacherLabel.set(
              `Docente asignado: ${personDisplayName(
                active.employee.first_names,
                active.employee.last_names,
                active.employee.employee_code ?? 'Docente',
              )}`,
            );
            this.noTeacherWarning.set(null);
          } else {
            this.assignedTeacherLabel.set(null);
            this.noTeacherWarning.set(NO_TEACHER_WARNING);
          }
        },
        error: () => {
          this.assignedTeacherLabel.set(null);
          this.noTeacherWarning.set(NO_TEACHER_WARNING);
        },
      });
  }
}
