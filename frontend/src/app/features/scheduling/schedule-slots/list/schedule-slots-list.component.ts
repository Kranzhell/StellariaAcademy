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

import { getApiErrorCode, getApiErrorMessage } from '@core/errors/api-error';
import { Permission, Role } from '@core/auth/permissions';
import { SessionService } from '@core/session/session.service';
import { fetchAllPages } from '@core/utils/fetch-all-pages.util';
import { personDisplayName } from '@core/utils/person-name';
import { AcademicCalendarService } from '@features/academic-calendar/academic-calendar.service';
import { SchoolYearResponse } from '@features/academic-calendar/academic-calendar.types';
import { DirectoryService } from '@features/directory/directory.service';
import { EnrollmentService } from '@features/enrollment/enrollment.service';
import {
  CourseResponse,
  CourseSubjectResponse,
  TeacherAssignmentResponse,
} from '@features/enrollment/enrollment.types';
import { MiHorarioComponent } from '../teacher/mi-horario.component';
import { SchedulingService } from '@features/scheduling/scheduling.service';
import {
  ClassroomResponse,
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
import { FormDialogComponent } from '@shared/form-dialog/form-dialog.component';
import { SelectComponent, SelectOption } from '@shared/select/select.component';
import { TextInputComponent } from '@shared/text-input/text-input.component';
import { IconComponent } from '@shared/icon/icon.component';

const PAGE_SIZE = 25;
/** 40 páginas × 25 bloques = 1000 bloques; tope defensivo de la grilla. */
const GRID_MAX_PAGES = 40;

const DAY_OF_WEEK_OPTIONS: ReadonlyArray<SelectOption> = [
  { value: '1', label: DAY_OF_WEEK_LABEL[1] },
  { value: '2', label: DAY_OF_WEEK_LABEL[2] },
  { value: '3', label: DAY_OF_WEEK_LABEL[3] },
  { value: '4', label: DAY_OF_WEEK_LABEL[4] },
  { value: '5', label: DAY_OF_WEEK_LABEL[5] },
  { value: '6', label: DAY_OF_WEEK_LABEL[6] },
  { value: '7', label: DAY_OF_WEEK_LABEL[7] },
];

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
  private readonly directory = inject(DirectoryService);
  private readonly route = inject(ActivatedRoute);
  private readonly router = inject(Router);
  private readonly destroyRef = inject(DestroyRef);
  private readonly session = inject(SessionService);

  /** El docente no usa la UI admin: renderiza su propio alcance. */
  protected readonly isTeacher = computed(() => this.session.role() === Role.Teacher);
  protected readonly canManage = computed(() => this.session.can(Permission.ScheduleManage));
  /** El filtro por docente exige leer empleados (docente no lo tiene). */
  protected readonly canFilterTeachers = computed(() =>
    this.session.can(Permission.EmployeeRead),
  );

  protected readonly items = signal<ScheduleSlotResponse[]>([]);
  protected readonly page = signal(1);
  protected readonly totalPages = signal(0);
  protected readonly loading = signal(false);
  protected readonly loadError = signal<string | null>(null);
  protected readonly searchTerm = signal('');
  protected readonly searchControl = new FormControl('', { nonNullable: true });

  protected readonly viewMode = signal<'list' | 'grid'>('list');
  protected readonly gridDays = [1, 2, 3, 4, 5].map((day) => ({
    value: day,
    label: DAY_OF_WEEK_LABEL[day],
  }));

  // ── Barra de filtros conectada al backend ────────────────

  protected readonly filterForm = new FormGroup({
    school_year_id: new FormControl('', { nonNullable: true }),
    course_id: new FormControl('', { nonNullable: true }),
    teacher_employee_id: new FormControl('', { nonNullable: true }),
    classroom_id: new FormControl('', { nonNullable: true }),
    term_id: new FormControl('', { nonNullable: true }),
  });
  /** Catálogo completo: base del año por defecto y de su restauración. */
  private readonly filterYears = signal<SchoolYearResponse[]>([]);
  protected readonly filterSchoolYearOptions = signal<SelectOption[]>([]);
  protected readonly filterCourseOptions = signal<SelectOption[]>([]);
  protected readonly filterTeacherOptions = signal<SelectOption[]>([]);
  protected readonly filterClassroomOptions = signal<SelectOption[]>([]);
  protected readonly filterTermOptions = signal<SelectOption[]>([]);

  protected readonly hasMore = computed(() => this.page() < this.totalPages());
  protected readonly isEmpty = computed(() => this.items().length === 0 && !this.loading() && !this.loadError());

  /** Filas de la grilla semanal: franja horaria × Lunes–Viernes. */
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

  // ── Modal crear (único diálogo, 9 campos del payload) ────

  protected readonly createOpen = signal(false);
  protected readonly createSubmitting = signal(false);
  protected readonly createError = signal<string | null>(null);
  protected readonly timeRangeError = signal<string | null>(null);
  protected readonly createFormId = 'create-schedule-slot-form';
  protected readonly dayOfWeekOptions = DAY_OF_WEEK_OPTIONS;

  protected readonly schoolYearOptions = signal<SelectOption[]>([]);
  protected readonly termOptions = signal<SelectOption[]>([]);
  protected readonly courseOptions = signal<SelectOption[]>([]);
  protected readonly courseSubjectOptions = signal<SelectOption[]>([]);
  protected readonly teacherAssignmentOptions = signal<SelectOption[]>([]);
  protected readonly classroomOptions = signal<SelectOption[]>([]);

  protected readonly createForm = new FormGroup({
    school_year_id: new FormControl('', { nonNullable: true, validators: [Validators.required] }),
    term_id: new FormControl(''),
    course_id: new FormControl('', { nonNullable: true, validators: [Validators.required] }),
    course_subject_id: new FormControl('', { nonNullable: true, validators: [Validators.required] }),
    teacher_assignment_id: new FormControl('', { nonNullable: true, validators: [Validators.required] }),
    classroom_id: new FormControl(''),
    day_of_week: new FormControl<string>('1', { nonNullable: true, validators: [Validators.required] }),
    starts_at: new FormControl('08:00', { nonNullable: true, validators: [Validators.required] }),
    ends_at: new FormControl('09:00', { nonNullable: true, validators: [Validators.required] }),
  });

  constructor() {
    // Los filtros viajan en la URL. Se leen antes de cualquier carga inicial
    // para no perder el enlace ?classroom_id= del detalle de aula.
    const params = this.route.snapshot.queryParamMap;
    const classroomFromQuery = params.get('classroom_id') ?? '';
    if (classroomFromQuery) {
      this.filterForm.controls.classroom_id.setValue(classroomFromQuery, { emitEvent: false });
      this.viewMode.set('grid');
    }
    for (const name of ['school_year_id', 'course_id', 'teacher_employee_id', 'term_id'] as const) {
      const value = params.get(name);
      if (value) {
        this.filterForm.controls[name].setValue(value, { emitEvent: false });
      }
    }
    const view = params.get('view');
    if (view === 'grid' || view === 'list') {
      this.viewMode.set(view);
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

    // Cambiar el año reinicia curso/lapso y recarga con los nuevos filtros.
    this.filterForm.controls.school_year_id.valueChanges
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe((syId) => {
        this.filterForm.controls.term_id.setValue('', { emitEvent: false });
        this.filterForm.controls.course_id.setValue('', { emitEvent: false });
        this.filterTermOptions.set([]);
        this.filterCourseOptions.set([]);
        if (syId) {
          this.loadCoursesForFilter(syId);
          this.loadTermsForFilter(syId);
        }
        this.reload();
      });

    // Cualquier otro filtro recarga la primera página contra el backend.
    for (const control of [
      this.filterForm.controls.course_id,
      this.filterForm.controls.teacher_employee_id,
      this.filterForm.controls.classroom_id,
      this.filterForm.controls.term_id,
    ]) {
      control.valueChanges
        .pipe(takeUntilDestroyed(this.destroyRef))
        .subscribe((value) => {
          if (value) {
            this.viewMode.set('grid');
          }
          this.syncQueryParams();
          this.reload();
        });
    }

    this.loadFilterDependencies();

    // Carga lazy de dependencias: al cambiar el año escolar se cargan los
    // lapsos, al cambiar el curso se cargan sus materias, al cambiar la
    // materia se cargan las asignaciones de docente activas.
    this.createForm.controls.school_year_id.valueChanges
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe((syId) => {
        this.createForm.controls.term_id.setValue('', { emitEvent: false });
        this.createForm.controls.course_id.setValue('', { emitEvent: false });
        this.createForm.controls.course_subject_id.setValue('', { emitEvent: false });
        this.createForm.controls.teacher_assignment_id.setValue('', { emitEvent: false });
        this.courseSubjectOptions.set([]);
        this.teacherAssignmentOptions.set([]);
        this.termOptions.set([]);
        this.courseOptions.set([]);
        if (syId) {
          this.loadTermsForYear(syId);
          this.loadCoursesForCreate(syId);
        }
      });

    this.createForm.controls.course_id.valueChanges
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe((courseId) => {
        this.createForm.controls.course_subject_id.setValue('', { emitEvent: false });
        this.createForm.controls.teacher_assignment_id.setValue('', { emitEvent: false });
        this.courseSubjectOptions.set([]);
        this.teacherAssignmentOptions.set([]);
        if (courseId) this.loadCourseSubjects(courseId);
      });

    this.createForm.controls.course_subject_id.valueChanges
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe((csId) => {
        this.createForm.controls.teacher_assignment_id.setValue('', { emitEvent: false });
        this.teacherAssignmentOptions.set([]);
        if (csId) this.loadTeacherAssignments(csId);
      });
  }

  /** Reinicia la paginación y descarta la petición en vuelo implícita. */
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
      // La grilla necesita todos los bloques del alcance; nunca se trunca a
      // la primera página. Tope defensivo de 1000 bloques (40 × 25).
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

  /** Filtros activos en el formato que consume `GET /schedule-slots`. */
  private buildFilterParams(): ListScheduleSlotsParams {
    const raw = this.filterForm.getRawValue();
    const q = this.searchTerm().trim();
    return {
      school_year_id: raw.school_year_id || undefined,
      course_id: raw.course_id || undefined,
      teacher_employee_id: raw.teacher_employee_id || undefined,
      classroom_id: raw.classroom_id || undefined,
      term_id: raw.term_id || undefined,
      ...(q ? { q } : {}),
    };
  }

  /** Espejo de los filtros en la URL (patrón `gradebook.component.ts`). */
  private syncQueryParams(): void {
    const raw = this.filterForm.getRawValue();
    void this.router.navigate([], {
      relativeTo: this.route,
      queryParams: {
        school_year_id: raw.school_year_id || null,
        course_id: raw.course_id || null,
        teacher_employee_id: raw.teacher_employee_id || null,
        classroom_id: raw.classroom_id || null,
        term_id: raw.term_id || null,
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
    // El año vuelve al default y con él se repueblan curso y lapso.
    const yearId = this.defaultYearId();
    this.filterForm.reset(
      {
        school_year_id: yearId,
        course_id: '',
        teacher_employee_id: '',
        classroom_id: '',
        term_id: '',
      },
      { emitEvent: false },
    );
    if (yearId) {
      this.loadCoursesForFilter(yearId);
      this.loadTermsForFilter(yearId);
    } else {
      this.filterCourseOptions.set([]);
      this.filterTermOptions.set([]);
    }
    this.viewMode.set('list');
    this.syncQueryParams();
    this.reload();
  }

  private loadFilterDependencies(): void {
    // Catálogo completo del selector de años (sin page_size fijo silencioso).
    fetchAllPages((page) => this.academicCalendar.listSchoolYears({ page, page_size: PAGE_SIZE }))
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (years: SchoolYearResponse[]) => {
          this.filterYears.set(years);
          this.filterSchoolYearOptions.set(
            years.map((year) => ({ value: year.id, label: year.name })),
          );
          // Sin año en la URL se aplica el default una sola vez: el propio
          // valueChanges del control ya recarga la tabla y sincroniza la URL.
          if (!this.filterForm.controls.school_year_id.value) {
            this.applyDefaultYear();
          }
        },
      });
    fetchAllPages<ClassroomResponse>(
      (page) => this.scheduling.listClassrooms({ page, page_size: PAGE_SIZE }),
    )
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (classrooms) => {
          this.filterClassroomOptions.set(
            classrooms.map((classroom) => ({ value: classroom.id, label: classroom.code })),
          );
        },
      });
    if (this.canFilterTeachers()) {
      fetchAllPages(
        (page) =>
          this.directory.listEmployees({ employee_type: 'teacher', page, page_size: PAGE_SIZE }),
      )
        .pipe(takeUntilDestroyed(this.destroyRef))
        .subscribe({
          next: (employees) => {
            this.filterTeacherOptions.set([
              { value: '', label: 'Todos los docentes' },
              ...employees.map((employee) => ({
                value: employee.id,
                label: `${employee.person.first_names} ${employee.person.last_names}${employee.employee_code ? ` (${employee.employee_code})` : ''}`,
              })),
            ]);
          },
        });
    }

    // Un año elegido en la URL manda y carga una sola vez; si no hay, la
    // suscripción del catálogo aplica el default (que dispara su valueChanges).
    if (this.filterForm.controls.school_year_id.value) {
      this.loadPage(1);
    }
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
      // La suscripción del control ya recarga y sincroniza la URL (una sola vez).
      this.filterForm.controls.school_year_id.setValue(yearId);
      this.syncQueryParams();
    } else {
      this.loadPage(1);
    }
  }

  private loadCoursesForFilter(schoolYearId: string): void {
    fetchAllPages<CourseResponse>(
      (page) =>
        this.enrollment.listCourses({ school_year_id: schoolYearId, page, page_size: PAGE_SIZE }),
    )
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (courses) => {
          this.filterCourseOptions.set([
            { value: '', label: 'Todos los cursos' },
            ...courses.map((course) => ({
              value: course.id,
              label: `${course.academic_level?.name ?? 'Curso'} · Sección ${course.section}`,
            })),
          ]);
        },
      });
  }

  private loadTermsForFilter(schoolYearId: string): void {
    this.academicCalendar
      .listTerms(schoolYearId)
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (terms) => {
          this.filterTermOptions.set([
            { value: '', label: 'Todo el año' },
            ...terms.map((term) => ({
              value: term.id,
              label: term.name ?? `Lapso ${term.term_number}`,
            })),
          ]);
        },
      });
  }

  protected retryLoad(): void {
    this.loadError.set(null);
    this.loadPage(this.page());
  }

  protected loadMore(): void {
    if (this.hasMore() && !this.loading()) {
      this.loadPage(this.page() + 1);
    }
  }

  protected clearSearch(): void {
    this.searchControl.setValue('');
  }

  protected slotLabel(s: ScheduleSlotResponse): string {
    return `${dayOfWeekLabel(s.day_of_week)} · ${formatTime(s.starts_at)}–${formatTime(s.ends_at)}`;
  }

  protected timeLabel(value: string | null | undefined): string {
    return formatTime(value);
  }

  protected classroomLabel(s: ScheduleSlotResponse): string {
    return s.classroom?.code ?? 'Sin aula';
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

  // ── Crear bloque ─────────────────────────────────────────

  protected openCreateDialog(): void {
    this.createError.set(null);
    this.timeRangeError.set(null);
    this.createForm.reset({
      school_year_id: '',
      term_id: '',
      course_id: '',
      course_subject_id: '',
      teacher_assignment_id: '',
      classroom_id: '',
      day_of_week: '1',
      starts_at: '08:00',
      ends_at: '09:00',
    });
    this.courseSubjectOptions.set([]);
    this.teacherAssignmentOptions.set([]);
    this.termOptions.set([]);
    this.courseOptions.set([]);
    this.loadCreateDependencies();
    this.createOpen.set(true);
  }

  protected closeCreateDialog(): void {
    this.createOpen.set(false);
  }

  /// Valida `ends_at > starts_at`; el backend usa `NaiveTime` y lo rechaza igual.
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
    this.createSubmitting.set(true);
    this.createError.set(null);
    const raw = this.createForm.getRawValue();
    const input: CreateScheduleSlotInput = {
      term_id: raw.term_id || undefined,
      course_id: raw.course_id,
      course_subject_id: raw.course_subject_id,
      teacher_assignment_id: raw.teacher_assignment_id,
      classroom_id: raw.classroom_id || undefined,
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
          const msg = code ? scheduleOverlapCopy(code) : 'No se pudo crear el bloque horario.';
          this.createError.set(msg);
        },
      });
  }

  private loadCreateDependencies(): void {
    fetchAllPages(
      (page) => this.academicCalendar.listSchoolYears({ page, page_size: PAGE_SIZE }),
    )
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (years) => {
          this.schoolYearOptions.set(years.map((sy) => ({ value: sy.id, label: sy.name })));
        },
      });
    fetchAllPages<ClassroomResponse>(
      (page) => this.scheduling.listClassrooms({ page, page_size: PAGE_SIZE }),
    )
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (classrooms) => {
          this.classroomOptions.set(
            classrooms.map((cl) => ({ value: cl.id, label: cl.code })),
          );
        },
      });
  }

  /// Cursos del año escolar elegido en el diálogo (nunca de otro año).
  private loadCoursesForCreate(schoolYearId: string): void {
    fetchAllPages<CourseResponse>(
      (page) =>
        this.enrollment.listCourses({ school_year_id: schoolYearId, page, page_size: PAGE_SIZE }),
    )
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (courses) => {
          this.courseOptions.set(
            courses.map((c) => ({
              value: c.id,
              label: `${c.academic_level?.name ?? 'Curso'} · Sección ${c.section}`,
            })),
          );
        },
      });
  }

  private loadTermsForYear(schoolYearId: string): void {
    this.academicCalendar
      .listTerms(schoolYearId)
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (terms) => {
          this.termOptions.set(
            terms.map((t) => ({
              value: t.id,
              label: t.name ?? `Lapso ${t.term_number}`,
            })),
          );
        },
      });
  }

  private loadCourseSubjects(courseId: string): void {
    fetchAllPages<CourseSubjectResponse>(
      (page) => this.enrollment.listCourseSubjects(courseId, { page, page_size: PAGE_SIZE }),
    )
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (courseSubjects) => {
          this.courseSubjectOptions.set(
            courseSubjects.map((cs) => ({
              value: cs.id,
              label: cs.subject?.name ?? 'Materia',
            })),
          );
        },
      });
  }

  private loadTeacherAssignments(courseSubjectId: string): void {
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
          // Solo asignaciones activas: las inactivas siempre dan 409 al crear.
          this.teacherAssignmentOptions.set(
            assignments
              .filter((assignment) => assignment.status === 'active')
              .map((assignment) => ({
                value: assignment.id,
                label: `${personDisplayName(
                  assignment.employee?.first_names,
                  assignment.employee?.last_names,
                  assignment.employee?.employee_code ?? 'Docente',
                )} · ${this.assignmentRoleLabel(assignment.role)}`,
              })),
          );
        },
      });
  }

  private assignmentRoleLabel(role: string): string {
    return (
      { primary: 'Principal', co_teacher: 'Co-docente', assistant: 'Asistente', substitute: 'Suplente' } as Record<string, string>
    )[role] ?? role;
  }
}
