import {
  Component,
  DestroyRef,
  Injector,
  afterNextRender,
  computed,
  effect,
  inject,
  input,
  signal,
} from '@angular/core';
import { Router, RouterLink } from '@angular/router';
import {
  FormControl,
  FormGroup,
  ReactiveFormsModule,
  Validators,
} from '@angular/forms';
import { takeUntilDestroyed } from '@angular/core/rxjs-interop';
import { forkJoin, of } from 'rxjs';
import { catchError, map } from 'rxjs/operators';

import { getApiErrorStatus, getApiErrorMessage } from '@core/errors/api-error';
import { fetchAllPages } from '@core/utils/fetch-all-pages.util';
import { Permission } from '@core/auth/permissions';
import { SessionService } from '@core/session/session.service';
import { personDisplayName } from '@core/utils/person-name';
import { EnrollmentService } from '@features/enrollment/enrollment.service';
import {
  CourseResponse,
  CourseSubjectResponse,
  EmployeeSummary,
  TeacherAssignmentResponse,
  UpdateCourseInput,
} from '@features/enrollment/enrollment.types';
import {
  DUPLICATE_TEAM_ERROR,
  DUPLICATE_TEAM_MESSAGE,
  distinctCourseTeamValidator,
} from '@features/enrollment/courses/course-team.validator';
import { gradingRegimeLabel } from '@features/enrollment/utils/enrollment-presentation';
import { sectionLabel } from '@features/enrollment/utils/section-planning';
import { SelectComponent, SelectOption } from '@shared/select/select.component';
import { TextInputComponent } from '@shared/text-input/text-input.component';
import { FormDialogComponent } from '@shared/form-dialog/form-dialog.component';
import { ConfirmDialogComponent } from '@shared/confirm-dialog/confirm-dialog.component';
import { ToastService } from '@shared/toast/toast.service';
import { IconComponent } from '@shared/icon/icon.component';
import { IntegerMaskDirective } from '@shared/masks/integer.mask.directive';
import { integerValidator } from '@core/validators/form.validators';

const ROLE_LABEL: Readonly<Record<string, string>> = {
  primary: 'Principal',
  co_teacher: 'Co-docente',
  assistant: 'Asistente',
  substitute: 'Suplente',
};

const HOMEROOM_SELECT_ID = 'course-edit-homeroom';

interface CourseSubjectSummary {
  id: string;
  subject_id: string;
  name: string | null;
  code: string | null;
  weekly_hours: number;
  is_specialty: boolean;
  grading_regime: string;
  /** Asignaciones docentes vigentes de esta materia (solo activas). */
  teachers: TeacherAssignmentResponse[];
}

@Component({
  selector: 'stl-course-detail',
  imports: [
    RouterLink,
    ReactiveFormsModule,
    TextInputComponent,
    SelectComponent,
    FormDialogComponent,
    ConfirmDialogComponent,
    IconComponent,
    IntegerMaskDirective,
  ],
  templateUrl: './course-detail.component.html',
  styleUrl: './course-detail.component.scss',
})
export class CourseDetailComponent {
  protected readonly id = input('');

  private readonly enrollment = inject(EnrollmentService);
  private readonly router = inject(Router);
  private readonly destroyRef = inject(DestroyRef);
  private readonly toast = inject(ToastService);
  private readonly session = inject(SessionService);
  private readonly injector = inject(Injector);

  protected readonly canManageCourse = computed(() => this.session.can(Permission.CourseManage));
  protected readonly canReadEmployees = computed(() => this.session.can(Permission.EmployeeRead));
  protected readonly canEnroll = computed(() => this.session.can(Permission.EnrollmentManage));

  protected readonly course = signal<CourseResponse | null>(null);
  protected readonly loading = signal(false);
  protected readonly loadError = signal<string | null>(null);
  protected readonly notFound = signal(false);

  /** Matrículas activas del curso para el checklist de configuración. */
  protected readonly activeEnrollmentCount = signal<number | null>(null);

  protected readonly courseSubjects = signal<CourseSubjectSummary[]>([]);
  protected readonly csLoading = signal(false);

  /// Checklist de configuración del curso con acciones directas para lo que falte.
  protected readonly configStatus = computed(() => {
    const course = this.course();
    const subjects = this.courseSubjects().length;
    const enrolled = this.activeEnrollmentCount();
    return [
      {
        key: 'homeroom',
        done: Boolean(course?.homeroom_teacher_id),
        label: course?.homeroom_teacher_id
          ? 'Docente guía asignado'
          : 'Docente guía pendiente',
      },
      {
        key: 'subjects',
        done: subjects > 0,
        label:
          subjects > 0
            ? `${subjects} materia${subjects === 1 ? '' : 's'} configurada${subjects === 1 ? '' : 's'}`
            : 'Sin materias configuradas',
      },
      {
        key: 'students',
        done: (enrolled ?? 0) > 0,
        label:
          enrolled === null
            ? 'Consultando matrículas…'
            : `${enrolled} / ${course?.max_capacity ?? 0} estudiantes matriculados`,
      },
    ];
  });

  // ── Estado del modal editar curso ─────────────────────────

  protected readonly editOpen = signal(false);
  protected readonly editSubmitting = signal(false);
  protected readonly editError = signal<string | null>(null);
  protected readonly editFormId = 'edit-course-form';
  /** El botón «Asignar docente guía» abre el modal con contexto propio. */
  protected readonly editFocusHomeroom = signal(false);
  protected readonly editDialogTitle = computed(() =>
    this.editFocusHomeroom() ? 'Asignar docente guía' : 'Editar curso',
  );
  protected readonly teacherOptionsForEdit = signal<SelectOption[]>([]);
  protected readonly assistantOptionsForEdit = signal<SelectOption[]>([]);
  protected readonly substituteOptionsForEdit = signal<SelectOption[]>([]);

  protected readonly editForm = new FormGroup(
    {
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
    return this.editForm.hasError(DUPLICATE_TEAM_ERROR);
  }

  // ── Estado del confirm delete ────────────────────────────

  protected readonly deleteOpen = signal(false);
  protected readonly deleteSubmitting = signal(false);
  protected readonly deleteError = signal<string | null>(null);

  constructor() {
    effect(() => {
      const id = this.id();
      if (id && this.course()?.id !== id) {
        this.load(id);
      }
    });
  }

  protected schoolYearLabel(): string {
    return this.course()?.school_year?.name ?? '—';
  }

  protected levelLabel(): string {
    return this.course()?.academic_level?.name ?? '—';
  }

  protected gradingRegime(course: CourseResponse): string {
    return gradingRegimeLabel(course.grading_regime);
  }

  protected courseSubjectRegime(cs: CourseSubjectSummary): string {
    return gradingRegimeLabel(cs.grading_regime);
  }

  protected teamMemberLabel(teacher: EmployeeSummary): string {
    const name = personDisplayName(teacher.first_names, teacher.last_names, 'Docente');
    return teacher.employee_code ? `${name} (${teacher.employee_code})` : name;
  }

  protected homeroomTeacherLabel(): string {
    const teacher = this.course()?.homeroom_teacher;
    if (!teacher) {
      return 'Sin asignar';
    }
    const name = personDisplayName(teacher.first_names, teacher.last_names, 'Docente');
    return teacher.employee_code ? `${name} (${teacher.employee_code})` : name;
  }

  protected specialtyLabel(cs: CourseSubjectSummary): string {
    return cs.is_specialty ? 'Especialidad' : 'Materia regular';
  }

  protected specialtyTone(cs: CourseSubjectSummary): string {
    return cs.is_specialty
      ? 'bg-(--stl-info-bg) text-(--stl-info)'
      : 'bg-(--stl-sunken) text-(--stl-ink-muted)';
  }

  protected assignmentRoleLabel(role: string): string {
    return ROLE_LABEL[role] ?? role;
  }

  protected teacherName(assignment: TeacherAssignmentResponse): string {
    return personDisplayName(
      assignment.employee?.first_names,
      assignment.employee?.last_names,
      assignment.employee?.employee_code ?? 'Docente',
    );
  }

  protected activeTeachers(cs: CourseSubjectSummary): TeacherAssignmentResponse[] {
    return cs.teachers.filter((assignment) => assignment.status === 'active');
  }

  // ── Editar curso ──────────────────────────────────────

  protected sectionLabel(section: string | null | undefined): string {
    return sectionLabel(section);
  }

  protected openEditCourseDialog(focusHomeroom = false): void {
    const c = this.course();
    if (!c) return;
    this.editError.set(null);
    this.editFocusHomeroom.set(focusHomeroom);
    this.editForm.reset({
      max_capacity: c.max_capacity,
      homeroom_teacher_id: c.homeroom_teacher_id ?? '',
      assistant_teacher_id: c.assistant_teacher_id ?? '',
      substitute_teacher_id: c.substitute_teacher_id ?? '',
    });
    this.loadTeamOptionsForEdit();
    this.editOpen.set(true);
    if (focusHomeroom && this.canReadEmployees()) {
      // El foco se aplica tras renderizar el diálogo. En entornos sin DOM
      // (SSR/tests) el título contextual ya deja claro el propósito del modal.
      afterNextRender(
        () => {
          try {
            document.getElementById(HOMEROOM_SELECT_ID)?.focus();
          } catch {
            // Sin documento disponible: no hay campo que enfocar.
          }
        },
        { injector: this.injector },
      );
    }
  }

  /** Abre el alta de curso prefijada con este año y nivel (siguiente sección). */
  protected openNewSection(): void {
    const c = this.course();
    if (!c) return;
    void this.router.navigate(['/enrollment/courses'], {
      queryParams: {
        new: 1,
        school_year_id: c.school_year_id,
        academic_level_id: c.academic_level_id,
      },
    });
  }

  protected closeEditCourseDialog(): void {
    this.editOpen.set(false);
  }

  protected submitEditCourse(): void {
    const c = this.course();
    if (!c || this.editForm.invalid) {
      this.editForm.markAllAsTouched();
      return;
    }
    this.editSubmitting.set(true);
    this.editError.set(null);
    const raw = this.editForm.getRawValue();
    const input: UpdateCourseInput = {
      max_capacity: raw.max_capacity ?? c.max_capacity,
      homeroom_teacher_id: raw.homeroom_teacher_id || null,
      assistant_teacher_id: raw.assistant_teacher_id || null,
      substitute_teacher_id: raw.substitute_teacher_id || null,
    };
    this.enrollment
      .updateCourse(c.id, input)
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (updated) => {
          this.course.set(updated);
          this.editSubmitting.set(false);
          this.editOpen.set(false);
        },
        error: (err) => {
          this.editSubmitting.set(false);
          this.editError.set(getApiErrorMessage(err, 'No se pudo actualizar el curso.'));
        },
      });
  }

  // ── Eliminar curso ──────────────────────────────────────

  protected openDeleteCourseDialog(): void {
    this.deleteError.set(null);
    this.deleteOpen.set(true);
  }

  protected closeDeleteCourseDialog(): void {
    this.deleteOpen.set(false);
  }

  protected confirmDeleteCourse(): void {
    const c = this.course();
    if (!c) return;
    this.deleteSubmitting.set(true);
    this.deleteError.set(null);
    this.enrollment
      .deleteCourse(c.id)
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: () => {
          this.deleteSubmitting.set(false);
          this.deleteOpen.set(false);
          this.toast.success('Curso eliminado.');
          this.router.navigate(['/enrollment/courses']);
        },
        error: (err) => {
          this.deleteSubmitting.set(false);
          this.deleteError.set(getApiErrorMessage(err, 'No se pudo eliminar el curso.'));
        },
      });
  }

  private loadTeamOptionsForEdit(): void {
    const course = this.course();
    const empty: SelectOption[] = [{ value: '', label: 'Sin asignar' }];
    if (!course || !this.canReadEmployees()) {
      return;
    }
    const request = (role: 'homeroom' | 'assistant' | 'substitute') =>
      this.enrollment
        .availableTeachers({
          school_year_id: course.school_year_id,
          for: role,
          exclude_course_id: course.id,
        })
        .pipe(catchError(() => of<EmployeeSummary[]>([])));
    // El titular actual de cada slot sigue apareciendo al editar el curso.
    forkJoin({
      homeroom: request('homeroom'),
      assistant: request('assistant'),
      substitute: request('substitute'),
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
        this.teacherOptionsForEdit.set(options(homeroom));
        this.assistantOptionsForEdit.set(options(assistant));
        this.substituteOptionsForEdit.set(options(substitute));
      });
  }

  /// Cuenta las matrículas activas del curso para el checklist de configuración.
  private loadEnrollmentCount(courseId: string): void {
    this.enrollment
      .listEnrollments({ course_id: courseId, status: 'active', page: 1, page_size: 1 })
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (page) => this.activeEnrollmentCount.set(page.total_items),
        error: () => this.activeEnrollmentCount.set(null),
      });
  }

  private load(id: string): void {
    this.loading.set(true);
    this.loadError.set(null);
    this.notFound.set(false);
    this.activeEnrollmentCount.set(null);
    this.enrollment
      .getCourse(id)
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (c) => {
          this.course.set(c);
          this.loading.set(false);
          this.loadCourseSubjects(c.id);
          this.loadEnrollmentCount(c.id);
        },
        error: (err) => {
          if (getApiErrorStatus(err) === 404) {
            this.notFound.set(true);
          } else {
            this.loadError.set(getApiErrorMessage(err, 'No se pudo cargar el curso.'));
          }
          this.loading.set(false);
        },
      });
  }

  protected retryLoad(): void {
    this.loadError.set(null);
    this.notFound.set(false);
    this.load(this.id());
  }

  private loadCourseSubjects(courseId: string): void {
    this.csLoading.set(true);
    fetchAllPages((page: number) => this.enrollment.listCourseSubjects(courseId, { page }))
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (items: CourseSubjectResponse[]) => {
          this.courseSubjects.set(
            items.map((cs) => ({
              id: cs.id,
              subject_id: cs.subject_id,
              name: cs.subject?.name ?? null,
              code: cs.subject?.code ?? null,
              weekly_hours: cs.weekly_hours,
              is_specialty: cs.subject?.is_specialty ?? false,
              grading_regime: String(cs.grading_regime),
              teachers: [],
            })),
          );
          this.csLoading.set(false);
          this.loadAssignmentsFor(this.courseSubjects());
        },
        error: () => {
          this.csLoading.set(false);
        },
      });
  }

  /// Carga las asignaciones de cada materia para mostrar su docente vigente.
  private loadAssignmentsFor(courseSubjects: CourseSubjectSummary[]): void {
    if (courseSubjects.length === 0) {
      return;
    }
    forkJoin(
      courseSubjects.map((cs) =>
        this.enrollment
          .listTeacherAssignments({ course_subject_id: cs.id, page: 1, page_size: 20 })
          .pipe(
            map((page) => [cs.id, page.items] as const),
            catchError(() => of([cs.id, [] as TeacherAssignmentResponse[]] as const)),
          ),
      ),
    )
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe((entries) => {
        const byCourseSubject = new Map(entries);
        this.courseSubjects.update((current) =>
          current.map((cs) => ({
            ...cs,
            teachers: byCourseSubject.get(cs.id) ?? [],
          })),
        );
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
