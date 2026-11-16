import { Component, DestroyRef, computed, inject, signal } from '@angular/core';
import { ActivatedRoute, Router, RouterLink, RouterLinkActive } from '@angular/router';
import {
  FormControl,
  FormGroup,
  ReactiveFormsModule,
  Validators,
} from '@angular/forms';
import { takeUntilDestroyed } from '@angular/core/rxjs-interop';
import { forkJoin, of } from 'rxjs';
import { catchError } from 'rxjs/operators';

import { getApiErrorMessage } from '@core/errors/api-error';
import { Permission, Role } from '@core/auth/permissions';
import { SessionService } from '@core/session/session.service';
import { AcademicCalendarService } from '@features/academic-calendar/academic-calendar.service';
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

const PAGE_SIZE = 25;

@Component({
  selector: 'stl-courses-list',
  imports: [
    RouterLink,
    RouterLinkActive,
    ReactiveFormsModule,
    TextInputComponent,
    SelectComponent,
    FormDialogComponent,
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
  protected readonly sectionLabel = sectionLabel;

  /** UUID del empleado autenticado cuando el rol es Teacher (filtro homeroom client-side). */
  protected readonly myEmployeeId = computed(() => {
    const role = this.session.role();
    if (role !== Role.Teacher) {
      return null;
    }
    return this.session.user()?.employee_id ?? null;
  });

  protected readonly showHomeroomBanner = computed(() => this.myEmployeeId() !== null);
  protected readonly canCreate = computed(() => this.session.can(Permission.CourseManage));
  /** Los selectores del equipo de aula solo existen si puede leer empleados. */
  protected readonly canPickTeam = computed(() => this.session.can(Permission.EmployeeRead));

  /** Si hay employeeId del docente, filtra a los cursos donde integra el equipo de aula. */
  protected readonly filtered = computed(() => {
    const myId = this.myEmployeeId();
    const items = this.items();
    const base = myId
      ? items.filter(
          (c) =>
            c.homeroom_teacher_id === myId ||
            c.assistant_teacher_id === myId ||
            c.substitute_teacher_id === myId,
        )
      : items;

    const term = this.searchTerm().trim().toLowerCase();
    if (!term) {
      return base;
    }
    return base.filter((c) => {
      const section = sectionLabel(c.section);
      const sy = c.school_year?.name ?? '';
      const al = c.academic_level?.name ?? '';
      return `${section} ${sy} ${al}`.toLowerCase().includes(term);
    });
  });

  protected readonly hasMore = computed(() => this.page() < this.totalPages());
  protected readonly isEmpty = computed(() => this.items().length === 0 && !this.loading() && !this.loadError());
  protected readonly hasNoMatches = computed(
    () => this.searchTerm().trim().length > 0 && this.filtered().length === 0,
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

  protected readonly createForm = new FormGroup({
    school_year_id: new FormControl('', { nonNullable: true, validators: [Validators.required] }),
    academic_level_id: new FormControl('', { nonNullable: true, validators: [Validators.required] }),
    max_capacity: new FormControl<number | null>(30, { validators: [Validators.required, Validators.min(1)] }),
    homeroom_teacher_id: new FormControl('', { nonNullable: true }),
    assistant_teacher_id: new FormControl('', { nonNullable: true }),
    substitute_teacher_id: new FormControl('', { nonNullable: true }),
  });

  constructor() {
    this.searchControl.valueChanges
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe((value) => {
        this.searchTerm.set(value);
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

    this.loadPage(1);
    this.openCreateFromQueryParams();
  }

  protected loadPage(page: number): void {
    this.loading.set(true);
    this.loadError.set(null);
    this.enrollment
      .listCourses({ page, page_size: PAGE_SIZE })
      .pipe(takeUntilDestroyed(this.destroyRef))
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
    this.searchControl.setValue('');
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
    this.enrollment
      .listCourses({
        school_year_id,
        academic_level_id,
        page: 1,
        page_size: 100,
      })
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (page) => {
          if (requestId !== this.previewRequestId) {
            return;
          }
          this.sectionPreview.set(
            planSectionPreview(page.items.map((course) => course.section)),
          );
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
    this.academicCalendar
      .listSchoolYears({ page: 1, page_size: 50 })
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (page) => {
          const selectable = page.items.filter((year) => year.status !== 'closed');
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
    // Solo niveles habilitados y fuera de la etapa apagada (Bachillerato).
    this.academicCalendar
      .listAcademicLevels()
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (levels) => {
          const selectable = [...levels]
            .filter((level) => level.is_active && level.stage !== 'high_school')
            .sort((a, b) => a.level_number - b.level_number);
          this.academicLevelOptions.set(
            selectable.map((level) => ({ value: level.id, label: level.name })),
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
