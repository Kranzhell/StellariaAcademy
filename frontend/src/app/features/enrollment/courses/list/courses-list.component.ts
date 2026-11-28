import { Component, DestroyRef, computed, inject, signal } from '@angular/core';
import { ActivatedRoute, Router, RouterLink } from '@angular/router';
import {
  FormControl,
  FormGroup,
  ReactiveFormsModule,
  Validators,
} from '@angular/forms';
import { takeUntilDestroyed } from '@angular/core/rxjs-interop';
import { Subject, debounceTime, distinctUntilChanged, forkJoin, of, takeUntil } from 'rxjs';
import { catchError } from 'rxjs/operators';

import { getApiErrorMessage } from '@core/errors/api-error';
import { fetchAllPages } from '@core/utils/fetch-all-pages.util';
import { Permission, Role } from '@core/auth/permissions';
import { SessionService } from '@core/session/session.service';
import { AcademicCalendarService } from '@features/academic-calendar/academic-calendar.service';
import {
  AcademicStage,
  STAGE_LABEL,
  SchoolYearResponse,
  schoolYearOptionLabel,
} from '@features/academic-calendar/academic-calendar.types';
import {
  DUPLICATE_TEAM_ERROR,
  DUPLICATE_TEAM_MESSAGE,
  distinctCourseTeamValidator,
} from '@features/enrollment/courses/course-team.validator';
import { EnrollmentService } from '@features/enrollment/enrollment.service';
import { CourseResponse, CreateCourseInput, EmployeeSummary, Page } from '@features/enrollment/enrollment.types';
import {
  SectionPreview,
  planSectionPreview,
  sectionLabel,
} from '@features/enrollment/utils/section-planning';
import { SelectComponent, SelectOption } from '@shared/select/select.component';
import { TextInputComponent } from '@shared/text-input/text-input.component';
import { FormDialogComponent } from '@shared/form-dialog/form-dialog.component';
import { ToastService } from '@shared/toast/toast.service';
import { IconComponent } from '@shared/icon/icon.component';
import { IntegerMaskDirective } from '@shared/masks/integer.mask.directive';
import { integerValidator } from '@core/validators/form.validators';

const PAGE_SIZE = 25;

@Component({
  selector: 'stl-courses-list',
  imports: [
    RouterLink,
    ReactiveFormsModule,
    TextInputComponent,
    SelectComponent,
    FormDialogComponent,
    IconComponent,
    IntegerMaskDirective,
  ],
  templateUrl: './courses-list.component.html',
  styleUrl: './courses-list.component.scss',
})
export class CoursesListComponent {

  private readonly enrollment = inject(EnrollmentService);
  private readonly academicCalendar = inject(AcademicCalendarService);
  private readonly session = inject(SessionService);
  private readonly router = inject(Router);
  private readonly route = inject(ActivatedRoute);
  private readonly toast = inject(ToastService);
  private readonly destroyRef = inject(DestroyRef);

  protected readonly items = signal<CourseResponse[]>([]);
  protected readonly page = signal(1);
  protected readonly totalPages = signal(1);
  protected readonly loading = signal(false);
  protected readonly loadError = signal<string | null>(null);
  protected readonly searchTerm = signal('');
  protected readonly searchControl = new FormControl('', { nonNullable: true });
  /** Año escolar del listado: el backend filtra en SQL por `school_year_id`. */
  protected readonly yearControl = new FormControl('', { nonNullable: true });
  protected readonly yearOptions = signal<SelectOption[]>([]);
  private readonly filterYears = signal<SchoolYearResponse[]>([]);
  private readonly selectedYearId = signal('');
  /** Cancela la petición en vuelo cuando cambia el año o la búsqueda. */
  private readonly filterChanged = new Subject<void>();
  protected readonly sectionLabel = sectionLabel;

  /** Aviso informativo: el servidor ya recorta el listado al alcance docente. */
  protected readonly showHomeroomBanner = computed(() => this.session.role() === Role.Teacher);
  protected readonly canCreate = computed(() => this.session.can(Permission.CourseManage));
  /** Los selectores del equipo de aula solo existen si puede leer empleados. */
  protected readonly canPickTeam = computed(() => this.session.can(Permission.EmployeeRead));

  protected readonly hasMore = computed(() => this.page() < this.totalPages());

  /** `Única` (U) va primero; el resto de secciones se ordena A → Z. */
  protected readonly sectionComparator = (a: string, b: string): number => {
    if (a === b) return 0;
    if (a === 'U') return -1;
    if (b === 'U') return 1;
    return a.localeCompare(b);
  };

  /** Agrupa la página actual por etapa en orden pedagógico (ADR-0024). */
  protected readonly courseGroups = computed(() => {
    const byStage = new Map<string, CourseResponse[]>();
    for (const course of this.items()) {
      const stage = String(course.academic_level?.stage ?? 'primary');
      const group = byStage.get(stage) ?? [];
      group.push(course);
      byStage.set(stage, group);
    }
    return (['preschool', 'primary'] as const)
      .filter((stage) => byStage.has(stage))
      .map((stage) => ({
        stage,
        label: STAGE_LABEL[stage as AcademicStage],
        courses: [...(byStage.get(stage) ?? [])].sort(
          (a, b) =>
            a.academic_level.level_number - b.academic_level.level_number ||
            this.sectionComparator(a.section, b.section),
        ),
      }));
  });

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

  // ── Estado del modal de creación ────────────────────────────

  protected readonly createOpen = signal(false);
  protected readonly createSubmitting = signal(false);
  protected readonly createError = signal<string | null>(null);
  protected readonly createFormId = 'create-course-form';

  protected readonly schoolYearOptions = signal<SelectOption[]>([]);
  protected readonly academicLevelOptions = signal<SelectOption[]>([]);
  protected readonly teacherOptions = signal<SelectOption[]>([]);
  protected readonly assistantOptions = signal<SelectOption[]>([]);
  protected readonly substituteOptions = signal<SelectOption[]>([]);
  /// Vista previa de la letra que tomará el curso nuevo (calculada por el
  /// espejo del algoritmo del backend).
  protected readonly sectionPreview = signal<SectionPreview | null>(null);
  private previewRequestId = 0;

  protected readonly createForm = new FormGroup(
    {
      school_year_id: new FormControl('', { nonNullable: true, validators: [Validators.required] }),
      academic_level_id: new FormControl('', { nonNullable: true, validators: [Validators.required] }),
      max_capacity: new FormControl<number | null>(30, {
        validators: [Validators.required, Validators.min(1), integerValidator(1, 999)],
      }),
      homeroom_teacher_id: new FormControl('', { nonNullable: true }),
      assistant_teacher_id: new FormControl('', { nonNullable: true }),
      substitute_teacher_id: new FormControl('', { nonNullable: true }),
    },
    { validators: [distinctCourseTeamValidator()] },
  );

  protected readonly duplicateTeamError = DUPLICATE_TEAM_ERROR;
  protected readonly duplicateTeamMessage = DUPLICATE_TEAM_MESSAGE;

  protected hasDuplicateTeacher(): boolean {
    return this.createForm.hasError(DUPLICATE_TEAM_ERROR);
  }

  constructor() {
    this.searchControl.valueChanges
      .pipe(debounceTime(300), takeUntilDestroyed(this.destroyRef))
      .subscribe((value) => {
        this.searchTerm.set(value.trim());
        this.reload();
      });

    this.createForm.controls.school_year_id.valueChanges
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe((schoolYearId) => {
        this.createForm.controls.homeroom_teacher_id.setValue('');
        this.createForm.controls.assistant_teacher_id.setValue('');
        this.createForm.controls.substitute_teacher_id.setValue('');
        this.loadTeamOptions(schoolYearId);
        this.refreshSectionPreview();
      });
    this.createForm.controls.academic_level_id.valueChanges
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe(() => this.refreshSectionPreview());

    this.yearControl.valueChanges
      .pipe(distinctUntilChanged(), takeUntilDestroyed(this.destroyRef))
      .subscribe((yearId) => {
        this.selectedYearId.set(yearId);
        this.reload();
      });

    const yearFromQuery = this.route.snapshot.queryParamMap.get('school_year_id') ?? '';
    if (yearFromQuery) {
      this.yearControl.setValue(yearFromQuery, { emitEvent: false });
      this.selectedYearId.set(yearFromQuery);
      this.reload();
    }
    this.loadFilterYears();
    this.openCreateFromQueryParams();
  }

  /** Catálogo completo: activo por defecto, o el planificado más reciente. */
  private loadFilterYears(): void {
    fetchAllPages((page: number) => this.academicCalendar.listSchoolYears({ page }))
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (years: SchoolYearResponse[]) => {
          this.filterYears.set(years);
          this.yearOptions.set(years.map((year) => ({
            value: year.id,
            label: schoolYearOptionLabel(year),
          })));
          if (!this.yearControl.value) {
            this.applyDefaultYear();
          }
        },
        error: () => this.yearOptions.set([]),
      });
  }

  /** Vigente o, en su defecto, el planificado más reciente del catálogo. */
  private defaultYearId(): string {
    const years = this.filterYears();
    const preferred =
      years.find((year) => year.status === 'active') ??
      [...years]
        .filter((year) => year.status === 'planned')
        .sort(
          (a, b) => b.start_date.localeCompare(a.start_date) || b.code.localeCompare(a.code),
        )[0];
    return preferred?.id ?? '';
  }

  private applyDefaultYear(): void {
    const yearId = this.defaultYearId();
    if (yearId) {
      // La suscripción del control ya dispara la recarga con el año elegido.
      this.yearControl.setValue(yearId);
    }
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
    const q = this.searchTerm().trim();
    const schoolYearId = this.selectedYearId();
    this.enrollment
      .listCourses({
        page,
        page_size: PAGE_SIZE,
        ...(schoolYearId ? { school_year_id: schoolYearId } : {}),
        ...(q ? { q } : {}),
      })
      .pipe(takeUntil(this.filterChanged), takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (result: Page<CourseResponse>) => {
          this.items.update((current) =>
            page === 1 ? result.items : [...current, ...result.items],
          );
          this.page.set(result.page);
          this.totalPages.set(result.total_pages);
          this.loading.set(false);
        },
        error: (err) => {
          this.loadError.set(getApiErrorMessage(err, 'No se pudieron cargar los cursos.'));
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
    this.searchControl.setValue('', { emitEvent: false });
    this.searchTerm.set('');
    this.reload();
  }

  protected courseTitle(c: CourseResponse): string {
    const levelName = c.academic_level?.name ?? 'Curso';
    return `${levelName} ${sectionLabel(c.section)}`.trim();
  }

  protected schoolYearLabel(c: CourseResponse): string {
    return c.school_year?.name ?? '—';
  }

  protected levelLabel(c: CourseResponse): string {
    return c.academic_level?.name ?? '—';
  }

  // ── Wizard de creación ──────────────────────────────────────

  protected openCreateDialog(prefill?: {
    school_year_id?: string;
    academic_level_id?: string;
  }): void {
    this.createError.set(null);
    this.sectionPreview.set(null);
    this.createForm.reset({
      school_year_id: '',
      academic_level_id: '',
      max_capacity: 30,
      homeroom_teacher_id: '',
      assistant_teacher_id: '',
      substitute_teacher_id: '',
    });
    this.loadCreateDependencies(prefill);
    this.createOpen.set(true);
  }

  /** El detalle del curso abre este modal prefijado con su año y nivel. */
  private openCreateFromQueryParams(): void {
    const params = this.route.snapshot.queryParamMap;
    if (params.get('new') !== '1' || !this.canCreate()) {
      return;
    }
    this.openCreateDialog({
      school_year_id: params.get('school_year_id') ?? undefined,
      academic_level_id: params.get('academic_level_id') ?? undefined,
    });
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
    const input: CreateCourseInput = {
      school_year_id: raw.school_year_id,
      academic_level_id: raw.academic_level_id,
      max_capacity: raw.max_capacity ?? 30,
      homeroom_teacher_id: raw.homeroom_teacher_id || null,
      assistant_teacher_id: raw.assistant_teacher_id || null,
      substitute_teacher_id: raw.substitute_teacher_id || null,
    };
    this.enrollment
      .createCourse(input)
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (created) => {
          this.createSubmitting.set(false);
          this.createOpen.set(false);
          const title = this.courseTitle(created);
          const inherited = created.copied_course_subjects ?? 0;
          const populated = created.populated_course_subjects ?? 0;
          const subjects = inherited > 0 ? inherited : populated;
          const origin = inherited > 0 ? 'heredada' : 'del catálogo';
          this.toast.success(
            subjects > 0
              ? `Curso ${title} creado con ${subjects} materia${subjects === 1 ? '' : 's'} ${origin}${subjects === 1 ? '' : 's'}.`
              : `Curso ${title} creado. Configura sus materias y docente guía.`,
          );
          this.router.navigate(['/enrollment/courses', created.id]);
        },
        error: (err) => {
          this.createSubmitting.set(false);
          this.createError.set(getApiErrorMessage(err, 'No se pudo crear el curso.'));
        },
      });
  }

  /** Vista previa de la sección: cuenta las secciones hermanas del año+nivel. */
  private refreshSectionPreview(): void {
    const { school_year_id, academic_level_id } = this.createForm.getRawValue();
    if (!school_year_id || !academic_level_id) {
      this.sectionPreview.set(null);
      return;
    }
    const requestId = ++this.previewRequestId;
    fetchAllPages((page: number) =>
      this.enrollment.listCourses({ school_year_id, academic_level_id, page }),
    )
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (courses) => {
          if (requestId !== this.previewRequestId) {
            return;
          }
          this.sectionPreview.set(planSectionPreview(courses.map((course) => course.section)));
        },
        error: () => {
          if (requestId === this.previewRequestId) {
            this.sectionPreview.set(null);
          }
        },
      });
  }

  private loadCreateDependencies(prefill?: {
    school_year_id?: string;
    academic_level_id?: string;
  }): void {
    // Solo años no cerrados; el vigente se preselecciona para acelerar el alta.
    fetchAllPages((page: number) => this.academicCalendar.listSchoolYears({ page }))
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (years) => {
          const selectable = years.filter((year) => year.status !== 'closed');
          this.schoolYearOptions.set(
            selectable.map((year) => ({ value: year.id, label: year.name })),
          );
          const preferred =
            selectable.find((year) => year.id === prefill?.school_year_id) ??
            selectable.find((year) => year.status === 'active') ??
            selectable[0];
          if (preferred) {
            this.createForm.controls.school_year_id.setValue(preferred.id);
          }
        },
      });
    // Solo niveles habilitados de Preescolar y Primaria.
    this.academicCalendar
      .listAcademicLevels()
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (levels) => {
          // El backend ya excluye high_school (ADR-0021); AcademicStage solo
          // cubre las etapas vigentes, así que aquí basta con filtrar is_active.
          const selectable = [...levels]
            .filter((level) => level.is_active)
            .sort(
              (a, b) => a.stage_order - b.stage_order || a.level_number - b.level_number,
            );
          this.academicLevelOptions.set(
            selectable.map((level) => ({
              value: level.id,
              label: level.name,
              group: STAGE_LABEL[level.stage],
            })),
          );
          if (prefill?.academic_level_id) {
            const exists = selectable.some((level) => level.id === prefill.academic_level_id);
            if (exists) {
              this.createForm.controls.academic_level_id.setValue(prefill.academic_level_id);
            }
          }
        },
      });
  }

  /// Los selectores del equipo de aula solo muestran docentes libres del año.
  private loadTeamOptions(schoolYearId: string): void {
    const empty: SelectOption[] = [{ value: '', label: 'Sin asignar' }];
    if (!this.canPickTeam() || !schoolYearId) {
      this.teacherOptions.set(empty);
      this.assistantOptions.set(empty);
      this.substituteOptions.set(empty);
      return;
    }
    forkJoin({
      homeroom: this.enrollment
        .availableTeachers({ school_year_id: schoolYearId, for: 'homeroom' })
        .pipe(catchError(() => of<EmployeeSummary[]>([]))),
      assistant: this.enrollment
        .availableTeachers({ school_year_id: schoolYearId, for: 'assistant' })
        .pipe(catchError(() => of<EmployeeSummary[]>([]))),
      substitute: this.enrollment
        .availableTeachers({ school_year_id: schoolYearId, for: 'substitute' })
        .pipe(catchError(() => of<EmployeeSummary[]>([]))),
    })
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe(({ homeroom, assistant, substitute }) => {
        const options = (employees: EmployeeSummary[]): SelectOption[] => [
          ...empty,
          ...employees.map((employee) => ({
            value: employee.id,
            label: this.employeeLabel(employee),
          })),
        ];
        this.teacherOptions.set(options(homeroom));
        this.assistantOptions.set(options(assistant));
        this.substituteOptions.set(options(substitute));
      });
  }

  private employeeLabel(employee: EmployeeSummary): string {
    const name = [employee.first_names, employee.last_names]
      .filter((part): part is string => Boolean(part))
      .join(' ')
      .trim();
    return employee.employee_code
      ? `${name || 'Docente'} (${employee.employee_code})`
      : name || 'Docente';
  }
}
