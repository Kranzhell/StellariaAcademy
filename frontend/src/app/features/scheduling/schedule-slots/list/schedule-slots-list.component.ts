import { Component, DestroyRef, computed, inject, signal } from '@angular/core';
import { ActivatedRoute, RouterLink } from '@angular/router';
import {
  FormControl,
  FormGroup,
  ReactiveFormsModule,
  Validators,
} from '@angular/forms';
import { takeUntilDestroyed } from '@angular/core/rxjs-interop';

import { getApiErrorCode, getApiErrorMessage } from '@core/errors/api-error';
import { Permission } from '@core/auth/permissions';
import { SessionService } from '@core/session/session.service';
import { personDisplayName } from '@core/utils/person-name';
import { AcademicCalendarService } from '@features/academic-calendar/academic-calendar.service';
import { DirectoryService } from '@features/directory/directory.service';
import { EnrollmentService } from '@features/enrollment/enrollment.service';
import {
  CourseResponse,
  CourseSubjectResponse,
  TeacherAssignmentResponse,
} from '@features/enrollment/enrollment.types';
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
import { SelectComponent, SelectOption } from '@shared/select/select.component';
import { TextInputComponent } from '@shared/text-input/text-input.component';
import { WizardFormDialogComponent } from '@shared/wizard-form-dialog/wizard-form-dialog.component';
import { WizardStep } from '@shared/wizard-steps/wizard-steps.component';
import { IconComponent } from '@shared/icon/icon.component';

const DAY_OF_WEEK_OPTIONS: ReadonlyArray<SelectOption> = [
  { value: '1', label: DAY_OF_WEEK_LABEL[1] },
  { value: '2', label: DAY_OF_WEEK_LABEL[2] },
  { value: '3', label: DAY_OF_WEEK_LABEL[3] },
  { value: '4', label: DAY_OF_WEEK_LABEL[4] },
  { value: '5', label: DAY_OF_WEEK_LABEL[5] },
  { value: '6', label: DAY_OF_WEEK_LABEL[6] },
  { value: '7', label: DAY_OF_WEEK_LABEL[7] },
];

const STEPS: ReadonlyArray<WizardStep> = [
  { id: 'when', label: 'Año y curso' },
  { id: 'who', label: 'Materia y docente' },
  { id: 'where', label: 'Aula y horario' },
];

const FIELDS_BY_STEP: ReadonlyArray<ReadonlyArray<string>> = [
  ['school_year_id', 'course_id'],
  ['course_subject_id', 'teacher_assignment_id'],
  ['day_of_week', 'starts_at', 'ends_at'],
];

@Component({
  selector: 'stl-schedule-slots-list',
  imports: [
    RouterLink,
    ReactiveFormsModule,
    TextInputComponent,
    SelectComponent,
    WizardFormDialogComponent,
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
  private readonly destroyRef = inject(DestroyRef);
  private readonly session = inject(SessionService);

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
  protected readonly filterSchoolYearOptions = signal<SelectOption[]>([]);
  protected readonly filterCourseOptions = signal<SelectOption[]>([]);
  protected readonly filterTeacherOptions = signal<SelectOption[]>([]);
  protected readonly filterClassroomOptions = signal<SelectOption[]>([]);
  protected readonly filterTermOptions = signal<SelectOption[]>([]);

  protected readonly hasMore = computed(() => this.page() < this.totalPages());
  protected readonly isEmpty = computed(() => this.items().length === 0 && !this.loading() && !this.loadError());
  protected readonly hasNoMatches = computed(
    () => this.searchTerm().trim().length > 0 && this.filtered().length === 0,
  );

  /** Filtra client-side por día, aula, sección, materia y docente. */
  protected readonly filtered = computed(() => {
    const term = this.searchTerm().trim().toLowerCase();
    if (!term) {
      return this.items();
    }
    return this.items().filter((s) => {
      const haystack = [
        dayOfWeekLabel(s.day_of_week),
        s.classroom?.code ?? '',
        slotCourseLabel(s),
        slotSubjectLabel(s),
        slotTeacherLabel(s),
        s.school_year?.name ?? '',
      ]
        .join(' ')
        .toLowerCase();
      return haystack.includes(term);
    });
  });

  /** Filas de la grilla semanal: franja horaria × Lunes–Viernes. */
  protected readonly gridRows = computed(() => {
    const slots = this.filtered().filter((slot) => slot.day_of_week <= 5);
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

  /** Aviso cuando la grilla solo puede pintar la primera página de 100. */
  protected readonly gridTruncated = computed(
    () => this.viewMode() === 'grid' && this.totalPages() > 1,
  );

  // ── Estado del modal crear (wizard 3 pasos) ────────────

  protected readonly createOpen = signal(false);
  protected readonly createSubmitting = signal(false);
  protected readonly createError = signal<string | null>(null);
  protected readonly timeRangeError = signal<string | null>(null);
  protected readonly createFormId = 'create-schedule-slot-form';
  protected readonly currentStep = signal(0);
  protected readonly steps = STEPS;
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
    this.searchControl.valueChanges
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe((value) => {
        this.searchTerm.set(value);
      });

    // Enlace desde el detalle de aula: preselecciona esa aula en modo grilla.
    const classroomFromQuery = this.route.snapshot.queryParamMap.get('classroom_id');
    if (classroomFromQuery) {
      this.filterForm.controls.classroom_id.setValue(classroomFromQuery, { emitEvent: false });
      this.viewMode.set('grid');
    }

    // Cambiar el año reinicia curso/lapso y recarga con los nuevos filtros.
    this.filterForm.controls.school_year_id.valueChanges
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe((syId) => {
        this.filterForm.controls.term_id.setValue('', { emitEvent: false });
        this.filterForm.controls.course_id.setValue('', { emitEvent: false });
        this.filterTermOptions.set([]);
        this.loadCoursesForFilter(syId);
        if (syId) {
          this.loadTermsForFilter(syId);
        }
        this.loadPage(1);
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
          this.loadPage(1);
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
          this.loadCoursesForWizard(syId);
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

  protected loadPage(page: number): void {
    this.loading.set(true);
    this.loadError.set(null);
    this.scheduling
      .listScheduleSlots({
        ...this.buildFilterParams(),
        page,
        page_size: this.viewMode() === 'grid' ? 100 : 25,
      })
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
    return {
      school_year_id: raw.school_year_id || undefined,
      course_id: raw.course_id || undefined,
      teacher_employee_id: raw.teacher_employee_id || undefined,
      classroom_id: raw.classroom_id || undefined,
      term_id: raw.term_id || undefined,
    };
  }

  protected toggleView(mode: 'list' | 'grid'): void {
    if (this.viewMode() === mode) {
      return;
    }
    this.viewMode.set(mode);
    this.loadPage(1);
  }

  protected clearFilters(): void {
    this.filterForm.reset(
      {
        school_year_id: '',
        course_id: '',
        teacher_employee_id: '',
        classroom_id: '',
        term_id: '',
      },
      { emitEvent: false },
    );
    this.filterCourseOptions.set([]);
    this.filterTermOptions.set([]);
    this.viewMode.set('list');
    this.loadPage(1);
  }

  private loadFilterDependencies(): void {
    this.academicCalendar
      .listSchoolYears({ page: 1, page_size: 50 })
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (page) => {
          this.filterSchoolYearOptions.set(
            page.items.map((year) => ({ value: year.id, label: year.name })),
          );
          const active = page.items.find((year) => year.status === 'active');
          if (active) {
            // Dispara el valueChanges del año y, con él, la primera carga.
            this.filterForm.controls.school_year_id.setValue(active.id);
          } else {
            this.loadPage(1);
          }
        },
        error: () => this.loadPage(1),
      });
    this.scheduling
      .listClassrooms({ page: 1, page_size: 100 })
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (page: Page<ClassroomResponse>) => {
          this.filterClassroomOptions.set(
            page.items.map((classroom) => ({ value: classroom.id, label: classroom.code })),
          );
        },
      });
    if (this.canFilterTeachers()) {
      this.directory
        .listEmployees({ employee_type: 'teacher', page: 1, page_size: 100 })
        .pipe(takeUntilDestroyed(this.destroyRef))
        .subscribe({
          next: (page) => {
            this.filterTeacherOptions.set([
              { value: '', label: 'Todos los docentes' },
              ...page.items.map((employee) => ({
                value: employee.id,
                label: `${employee.person.first_names} ${employee.person.last_names}${employee.employee_code ? ` (${employee.employee_code})` : ''}`,
              })),
            ]);
          },
        });
    }
  }

  private loadCoursesForFilter(schoolYearId: string): void {
    if (!schoolYearId) {
      this.filterCourseOptions.set([]);
      return;
    }
    this.enrollment
      .listCourses({ school_year_id: schoolYearId, page: 1, page_size: 100 })
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (page: Page<CourseResponse>) => {
          this.filterCourseOptions.set([
            { value: '', label: 'Todos los cursos' },
            ...page.items.map((course) => ({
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
    this.loadPage(1);
  }


  protected loadMore(): void {
    if (this.hasMore()) {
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

  // ── Wizard de creación ──────────────────────────────────

  protected openCreateDialog(): void {
    this.createError.set(null);
    this.timeRangeError.set(null);
    this.currentStep.set(0);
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

  protected onNext(): void {
    if (!this.validateCurrentStep()) return;
    this.currentStep.update((n) => Math.min(n + 1, this.steps.length - 1));
  }

  protected onPrevious(): void {
    this.currentStep.update((n) => Math.max(n - 1, 0));
  }

  private validateCurrentStep(): boolean {
    const step = this.currentStep();
    const fields = FIELDS_BY_STEP[step] ?? [];
    const allValid = fields.every((name) => this.createForm.get(name)?.valid);
    if (!allValid) {
      fields.forEach((name) => this.createForm.get(name)?.markAsTouched());
      return false;
    }
    // El paso 3 exige una franja coherente además del formato.
    if (step === 2 && !this.validateTimeRange()) {
      return false;
    }
    return true;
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
      this.currentStep.set(2);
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
    this.academicCalendar
      .listSchoolYears({ page: 1, page_size: 50 })
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (page) => {
          this.schoolYearOptions.set(page.items.map((sy) => ({ value: sy.id, label: sy.name })));
        },
      });
    this.scheduling
      .listClassrooms({ page: 1, page_size: 100 })
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (page: Page<ClassroomResponse>) => {
          this.classroomOptions.set(
            page.items.map((cl) => ({ value: cl.id, label: cl.code })),
          );
        },
      });
  }

  /// Cursos del año escolar elegido en el paso 1 (nunca de otro año).
  private loadCoursesForWizard(schoolYearId: string): void {
    this.enrollment
      .listCourses({ school_year_id: schoolYearId, page: 1, page_size: 100 })
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (page: Page<CourseResponse>) => {
          this.courseOptions.set(
            page.items.map((c) => ({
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
    this.enrollment
      .listCourseSubjects(courseId, { page: 1, page_size: 100 })
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (page) => {
          this.courseSubjectOptions.set(
            page.items.map((cs) => ({
              value: cs.id,
              label: cs.subject?.name ?? 'Materia',
            })),
          );
        },
      });
  }

  private loadTeacherAssignments(courseSubjectId: string): void {
    this.enrollment
      .listTeacherAssignments({ course_subject_id: courseSubjectId, page: 1, page_size: 50 })
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (page) => {
          // Solo asignaciones activas: las inactivas siempre dan 409 al crear.
          this.teacherAssignmentOptions.set(
            page.items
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
