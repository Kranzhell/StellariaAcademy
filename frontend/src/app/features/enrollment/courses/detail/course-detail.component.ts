import { Component, DestroyRef, computed, effect, inject, input, signal } from '@angular/core';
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
import { Permission } from '@core/auth/permissions';
import { SessionService } from '@core/session/session.service';
import { personDisplayName } from '@core/utils/person-name';
import { DirectoryService } from '@features/directory/directory.service';
import { EnrollmentService } from '@features/enrollment/enrollment.service';
import {
  CourseResponse,
  CourseSubjectResponse,
  CreateCourseSubjectInput,
  CreateTeacherAssignmentInput,
  EmployeeSummary,
  Page,
  SubjectResponse,
  TeacherAssignmentResponse,
  TeacherAssignmentRole,
  TeacherAssignmentStatus,
  UpdateCourseInput,
  UpdateCourseSubjectInput,
} from '@features/enrollment/enrollment.types';
import { gradingRegimeLabel } from '@features/enrollment/utils/enrollment-presentation';
import { sectionLabel } from '@features/enrollment/utils/section-planning';
import {
  subjectAppliesToStage,
  subjectStageLabel,
} from '@features/enrollment/utils/subject-stages';
import { SelectComponent, SelectOption } from '@shared/select/select.component';
import { TextInputComponent } from '@shared/text-input/text-input.component';
import { FormDialogComponent } from '@shared/form-dialog/form-dialog.component';
import { ConfirmDialogComponent } from '@shared/confirm-dialog/confirm-dialog.component';
import { ToastService } from '@shared/toast/toast.service';

const ROLE_OPTIONS: ReadonlyArray<SelectOption> = [
  { value: 'primary', label: 'Principal' },
  { value: 'co_teacher', label: 'Co-docente' },
  { value: 'assistant', label: 'Asistente' },
  { value: 'substitute', label: 'Suplente' },
];

const ROLE_LABEL: Readonly<Record<string, string>> = {
  primary: 'Principal',
  co_teacher: 'Co-docente',
  assistant: 'Asistente',
  substitute: 'Suplente',
};

const STATUS_OPTIONS: ReadonlyArray<SelectOption> = [
  { value: 'active', label: 'Activa' },
  { value: 'inactive', label: 'Inactiva' },
];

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
  ],
  templateUrl: './course-detail.component.html',
  styleUrl: './course-detail.component.scss',
})
export class CourseDetailComponent {
  protected readonly id = input('');

  private readonly enrollment = inject(EnrollmentService);
  private readonly directory = inject(DirectoryService);
  private readonly router = inject(Router);
  private readonly destroyRef = inject(DestroyRef);
  private readonly toast = inject(ToastService);
  private readonly session = inject(SessionService);

  protected readonly canManageCourse = computed(() => this.session.can(Permission.CourseManage));
  protected readonly canManageSubjects = computed(() =>
    this.session.can(Permission.CourseSubjectManage),
  );
  protected readonly canManageAssignments = computed(() =>
    this.session.can(Permission.TeacherAssignmentManage),
  );
  /** Sin `EmployeeRead`, `GET /employees` responde 403: no se llama. */
  protected readonly canReadEmployees = computed(() => this.session.can(Permission.EmployeeRead));

  protected readonly course = signal<CourseResponse | null>(null);
  protected readonly loading = signal(false);
  protected readonly loadError = signal<string | null>(null);
  protected readonly notFound = signal(false);

  /// Estudiantes activos del curso (para el estado de configuración).
  protected readonly activeEnrollmentCount = signal<number | null>(null);

  /// Materias del curso (course_subjects). Se cargan al renderizar el detail.
  protected readonly courseSubjects = signal<CourseSubjectSummary[]>([]);
  protected readonly csLoading = signal(false);

  // ── Pensum por checkboxes ──────────────────────────────────

  /// Catálogo de materias que aplican a la etapa del curso.
  protected readonly pensumSubjects = signal<SubjectResponse[]>([]);
  protected readonly pensumLoading = signal(false);
  protected readonly pensumSaving = signal<string | null>(null);
  protected readonly pensumError = signal<string | null>(null);
  /// Replica el alta/baja en las secciones hermanas del grado.
  protected readonly propagatePensum = signal(false);

  /// Cruza el catálogo de la etapa con las materias activas del curso.
  protected readonly pensumRows = computed(() => {
    const inCourse = new Map(this.courseSubjects().map((cs) => [cs.subject_id, cs]));
    return this.pensumSubjects().map((subject) => ({
      subject,
      courseSubject: inCourse.get(subject.id) ?? null,
    }));
  });

  // ── Especialista del año (modal) ───────────────────────────

  protected readonly specialistOpen = signal(false);
  protected readonly specialistSubmitting = signal(false);
  protected readonly specialistError = signal<string | null>(null);
  protected readonly specialistSubject = signal<CourseSubjectSummary | null>(null);
  protected readonly specialistTeacherOptions = signal<SelectOption[]>([]);
  protected readonly specialistFormId = 'assign-specialist-form';

  protected readonly specialistForm = new FormGroup({
    employee_id: new FormControl('', { nonNullable: true, validators: [Validators.required] }),
  });

  protected readonly canEnroll = computed(() => this.session.can(Permission.EnrollmentManage));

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

  // ── Estado del modal agregar materia ─────────────────────────

  protected readonly addOpen = signal(false);
  protected readonly addSubmitting = signal(false);
  protected readonly addError = signal<string | null>(null);
  protected readonly addFormId = 'add-course-subject-form';
  protected readonly subjectCatalog = signal<SubjectResponse[]>([]);
  protected readonly showOtherStages = signal(false);
  protected readonly propagateAdd = signal(false);
  /// Hay más de una sección viva del mismo (año, nivel): habilitan los flags
  /// de sincronización del pensum.
  protected readonly hasSiblings = signal(false);

  protected readonly addForm = new FormGroup({
    subject_id: new FormControl('', { nonNullable: true, validators: [Validators.required] }),
    weekly_hours: new FormControl<number | null>(0, { validators: [Validators.min(0)] }),
  });

  /**
   * Materias del selector: por defecto solo las que aplican al nivel del curso
   * (y las globales). Las de otras etapas/años quedan detrás de un checkbox
   * explícito para no mezclar pensums.
   */
  protected readonly subjectOptions = computed<SelectOption[]>(() => {
    const course = this.course();
    if (!course) {
      return [];
    }
    const stage = course.academic_level.stage;
    const alreadyInCourse = new Set(this.courseSubjects().map((cs) => cs.subject_id));
    const available = this.subjectCatalog().filter(
      (subject) => !alreadyInCourse.has(subject.id),
    );
    const matching = available.filter((subject) =>
      subjectAppliesToStage(subject, stage),
    );
    const others = available.filter(
      (subject) => !subjectAppliesToStage(subject, stage),
    );
    const options: SelectOption[] = [
      ...matching
        .map((subject) => this.subjectOption(subject)),
    ];
    if (this.showOtherStages()) {
      options.push(
        ...others.map((subject) => ({
          value: subject.id,
          label: `${this.subjectLabel(subject)} · ${subjectStageLabel(subject)}`,
        })),
      );
    }
    return options;
  });

  // ── Estado del modal asignar docente ────────────────────────

  protected readonly assignOpen = signal(false);
  protected readonly assignSubmitting = signal(false);
  protected readonly assignError = signal<string | null>(null);
  protected readonly assignFormId = 'assign-teacher-form';
  protected readonly roleOptions = ROLE_OPTIONS;
  protected readonly statusOptions = STATUS_OPTIONS;
  protected readonly teacherOptions = signal<SelectOption[]>([]);

  protected readonly assignForm = new FormGroup({
    course_subject_id: new FormControl('', { nonNullable: true, validators: [Validators.required] }),
    employee_id: new FormControl('', { nonNullable: true, validators: [Validators.required] }),
    role: new FormControl<TeacherAssignmentRole>('primary', { nonNullable: true }),
    status: new FormControl<TeacherAssignmentStatus>('active', { nonNullable: true }),
    workload_percentage: new FormControl<number | null>(100, { validators: [Validators.min(0), Validators.max(100)] }),
  });

  // ── Estado del modal editar curso ─────────────────────────

  protected readonly editOpen = signal(false);
  protected readonly editSubmitting = signal(false);
  protected readonly editError = signal<string | null>(null);
  protected readonly editFormId = 'edit-course-form';
  protected readonly teacherOptionsForEdit = signal<SelectOption[]>([]);
  protected readonly assistantOptionsForEdit = signal<SelectOption[]>([]);
  protected readonly substituteOptionsForEdit = signal<SelectOption[]>([]);

  protected readonly editForm = new FormGroup({
    max_capacity: new FormControl<number | null>(30, { validators: [Validators.required, Validators.min(1)] }),
    homeroom_teacher_id: new FormControl('', { nonNullable: true }),
    assistant_teacher_id: new FormControl('', { nonNullable: true }),
    substitute_teacher_id: new FormControl('', { nonNullable: true }),
  });

  // ── Estado del modal editar course_subject ─────────────────

  protected readonly editSubjectOpen = signal(false);
  protected readonly editSubjectSubmitting = signal(false);
  protected readonly editSubjectError = signal<string | null>(null);
  protected readonly editSubjectFormId = 'edit-course-subject-form';
  protected readonly editingCourseSubject = signal<CourseSubjectSummary | null>(null);
  protected readonly propagateEdit = signal(false);

  protected readonly editSubjectForm = new FormGroup({
    weekly_hours: new FormControl<number | null>(0, { validators: [Validators.min(0)] }),
  });

  // ── Estado del confirm delete ────────────────────────────

  protected readonly deleteOpen = signal(false);
  protected readonly deleteSubmitting = signal(false);
  protected readonly deleteError = signal<string | null>(null);

  protected readonly removeSubjectOpen = signal(false);
  protected readonly removeSubjectSubmitting = signal(false);
  protected readonly removeSubjectError = signal<string | null>(null);
  protected readonly removingCourseSubject = signal<CourseSubjectSummary | null>(null);
  protected readonly propagateRemove = signal(false);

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
      ? 'bg-(--color-accent-warm-soft) text-(--color-accent-warm)'
      : 'bg-(--color-surface-sunken) text-(--color-text-muted)';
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

  protected courseSubjectOptions(): SelectOption[] {
    return this.courseSubjects().map((cs) => ({
      value: cs.id,
      label: `${cs.name ?? '—'}${cs.code ? ` (${cs.code})` : ''}`,
    }));
  }

  // ── Editar curso ──────────────────────────────────────

  protected sectionLabel(section: string | null | undefined): string {
    return sectionLabel(section);
  }

  protected openEditCourseDialog(): void {
    const c = this.course();
    if (!c) return;
    this.editError.set(null);
    this.editForm.reset({
      max_capacity: c.max_capacity,
      homeroom_teacher_id: c.homeroom_teacher_id ?? '',
      assistant_teacher_id: c.assistant_teacher_id ?? '',
      substitute_teacher_id: c.substitute_teacher_id ?? '',
    });
    this.loadTeamOptionsForEdit();
    this.editOpen.set(true);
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

  // ── Editar course_subject ───────────────────────────────

  protected openEditCourseSubjectDialog(cs: CourseSubjectSummary): void {
    this.editSubjectError.set(null);
    this.propagateEdit.set(false);
    this.editingCourseSubject.set(cs);
    this.editSubjectForm.reset({
      weekly_hours: cs.weekly_hours,
    });
    this.editSubjectOpen.set(true);
  }

  protected closeEditCourseSubjectDialog(): void {
    this.editSubjectOpen.set(false);
  }

  protected submitEditCourseSubject(): void {
    const course = this.course();
    const cs = this.editingCourseSubject();
    if (!course || !cs || this.editSubjectForm.invalid) {
      this.editSubjectForm.markAllAsTouched();
      return;
    }
    this.editSubjectSubmitting.set(true);
    this.editSubjectError.set(null);
    const raw = this.editSubjectForm.getRawValue();
    const input: UpdateCourseSubjectInput = {
      weekly_hours: raw.weekly_hours ?? cs.weekly_hours,
      propagate_to_siblings: this.propagateEdit(),
    };
    this.enrollment
      .updateCourseSubject(course.id, cs.id, input)
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: () => {
          this.editSubjectSubmitting.set(false);
          this.editSubjectOpen.set(false);
          this.loadCourseSubjects(course.id);
        },
        error: (err) => {
          this.editSubjectSubmitting.set(false);
          this.editSubjectError.set(getApiErrorMessage(err, 'No se pudo actualizar la materia del curso.'));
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

  // ── Eliminar course_subject ────────────────────────────

  protected openRemoveCourseSubjectDialog(cs: CourseSubjectSummary): void {
    this.removeSubjectError.set(null);
    this.propagateRemove.set(false);
    this.removingCourseSubject.set(cs);
    this.removeSubjectOpen.set(true);
  }

  protected closeRemoveCourseSubjectDialog(): void {
    this.removeSubjectOpen.set(false);
  }

  protected confirmRemoveCourseSubject(): void {
    const course = this.course();
    const cs = this.removingCourseSubject();
    if (!course || !cs) return;
    this.removeSubjectSubmitting.set(true);
    this.removeSubjectError.set(null);
    this.enrollment
      .deleteCourseSubject(course.id, cs.id, {
        propagate_to_siblings: this.propagateRemove(),
      })
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: () => {
          this.removeSubjectSubmitting.set(false);
          this.removeSubjectOpen.set(false);
          this.toast.success('Materia quitada del curso.');
          this.loadCourseSubjects(course.id);
        },
        error: (err) => {
          this.removeSubjectSubmitting.set(false);
          this.removeSubjectError.set(getApiErrorMessage(err, 'No se pudo eliminar la materia del curso.'));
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
          this.loadSiblings(c);
          this.loadPensumCatalog(c);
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
    this.enrollment
      .listCourseSubjects(courseId, { page: 1, page_size: 100 })
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (page: Page<CourseSubjectResponse>) => {
          this.courseSubjects.set(
            page.items.map((cs) => ({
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
  private loadAssignmentsFor(courseSubjects: CourseSubjectSummary[]): void {    if (courseSubjects.length === 0) {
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

  // ── Pensum por checkboxes ──────────────────────────────────

  /// Carga el catálogo de materias que aplican a la etapa del curso.
  private loadPensumCatalog(course: CourseResponse): void {
    this.pensumLoading.set(true);
    this.pensumError.set(null);
    this.enrollment
      .listSubjects({
        stage: course.academic_level.stage,
        page: 1,
        page_size: 100,
      })
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (page: Page<SubjectResponse>) => {
          this.pensumSubjects.set(page.items);
          this.pensumLoading.set(false);
        },
        error: () => {
          this.pensumSubjects.set([]);
          this.pensumLoading.set(false);
        },
      });
  }

  /// Activa o desactiva una materia del pensum del curso (y opcionalmente de
  /// sus secciones hermanas).
  protected togglePensum(subject: SubjectResponse, checked: boolean): void {
    const course = this.course();
    if (!course || this.pensumSaving()) {
      return;
    }
    this.pensumError.set(null);
    const propagate = this.propagatePensum();
    if (checked) {
      this.pensumSaving.set(subject.id);
      this.enrollment
        .createCourseSubject(course.id, {
          subject_id: subject.id,
          propagate_to_siblings: propagate,
        })
        .pipe(takeUntilDestroyed(this.destroyRef))
        .subscribe({
          next: () => this.afterPensumChange(course.id),
          error: (err) => this.failPensum(err),
        });
      return;
    }
    const existing = this.courseSubjects().find((cs) => cs.subject_id === subject.id);
    if (!existing) {
      return;
    }
    this.pensumSaving.set(subject.id);
    this.enrollment
      .deleteCourseSubject(course.id, existing.id, { propagate_to_siblings: propagate })
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: () => this.afterPensumChange(course.id),
        error: (err) => this.failPensum(err),
      });
  }

  protected togglePensumEvent(subject: SubjectResponse, event: Event): void {
    this.togglePensum(subject, (event.target as HTMLInputElement).checked);
  }

  private afterPensumChange(courseId: string): void {
    this.pensumSaving.set(null);
    this.loadCourseSubjects(courseId);
  }

  private failPensum(err: unknown): void {
    this.pensumSaving.set(null);
    this.pensumError.set(getApiErrorMessage(err, 'No se pudo actualizar el pensum.'));
  }

  protected togglePropagatePensum(event: Event): void {
    this.propagatePensum.set((event.target as HTMLInputElement).checked);
  }

  // ── Especialista del año ───────────────────────────────────

  protected hasActiveTeacher(cs: CourseSubjectSummary): boolean {
    return this.activeTeachers(cs).length > 0;
  }

  /// Abre la asignación del especialista del año para una materia que aún no
  /// tiene titular.
  protected openSpecialistDialog(cs: CourseSubjectSummary): void {
    const course = this.course();
    if (!course) return;
    this.specialistError.set(null);
    this.specialistSubject.set(cs);
    this.specialistForm.reset({ employee_id: '' });
    this.specialistTeacherOptions.set([]);
    this.enrollment
      .availableTeachers({ school_year_id: course.school_year_id, for: 'specialist' })
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (employees: EmployeeSummary[]) => {
          this.specialistTeacherOptions.set(
            employees.map((employee) => ({
              value: employee.id,
              label: this.employeeLabel(employee),
            })),
          );
        },
        error: () => this.specialistTeacherOptions.set([]),
      });
    this.specialistOpen.set(true);
  }

  protected closeSpecialistDialog(): void {
    this.specialistOpen.set(false);
  }

  protected submitSpecialist(): void {
    const course = this.course();
    const cs = this.specialistSubject();
    if (!course || !cs || this.specialistForm.invalid) {
      this.specialistForm.markAllAsTouched();
      return;
    }
    this.specialistSubmitting.set(true);
    this.specialistError.set(null);
    this.enrollment
      .createSpecialistAssignment({
        school_year_id: course.school_year_id,
        subject_id: cs.subject_id,
        employee_id: this.specialistForm.controls.employee_id.value,
      })
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: () => {
          this.specialistSubmitting.set(false);
          this.specialistOpen.set(false);
          this.toast.success('Especialista asignado al año.');
          this.loadCourseSubjects(course.id);
        },
        error: (err) => {
          this.specialistSubmitting.set(false);
          this.specialistError.set(
            getApiErrorMessage(err, 'No se pudo asignar el especialista.'),
          );
        },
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

  protected openAddSubjectDialog(): void {
    this.addError.set(null);
    this.propagateAdd.set(false);
    this.showOtherStages.set(false);
    this.addForm.reset({
      subject_id: '',
      weekly_hours: 0,
    });
    this.loadSubjectOptions();
    this.addOpen.set(true);
  }

  protected closeAddSubjectDialog(): void {
    this.addOpen.set(false);
  }

  protected submitAddSubject(): void {
    const course = this.course();
    if (!course || this.addForm.invalid) {
      this.addForm.markAllAsTouched();
      return;
    }
    this.addSubmitting.set(true);
    this.addError.set(null);
    const raw = this.addForm.getRawValue();
    const input: CreateCourseSubjectInput = {
      subject_id: raw.subject_id,
      weekly_hours: raw.weekly_hours ?? 0,
      propagate_to_siblings: this.propagateAdd(),
    };
    this.enrollment
      .createCourseSubject(course.id, input)
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: () => {
          this.addSubmitting.set(false);
          this.addOpen.set(false);
          this.loadCourseSubjects(course.id);
        },
        error: (err) => {
          this.addSubmitting.set(false);
          this.addError.set(getApiErrorMessage(err, 'No se pudo agregar la materia al curso.'));
        },
      });
  }

  protected openAssignDialog(): void {
    this.assignError.set(null);
    this.assignForm.reset({
      course_subject_id: '',
      employee_id: '',
      role: 'primary',
      status: 'active',
      workload_percentage: 100,
    });
    this.loadTeacherOptions();
    this.assignOpen.set(true);
  }

  protected closeAssignDialog(): void {
    this.assignOpen.set(false);
  }

  protected submitAssign(): void {
    if (this.assignForm.invalid) {
      this.assignForm.markAllAsTouched();
      return;
    }
    this.assignSubmitting.set(true);
    this.assignError.set(null);
    const raw = this.assignForm.getRawValue();
    const input: CreateTeacherAssignmentInput = {
      course_subject_id: raw.course_subject_id,
      employee_id: raw.employee_id,
      role: raw.role,
      status: raw.status,
      workload_percentage: raw.workload_percentage ?? 100,
    };
    this.enrollment
      .createTeacherAssignment(input)
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: () => {
          this.assignSubmitting.set(false);
          this.assignOpen.set(false);
          this.toast.success('Docente asignado a la materia.');
          const course = this.course();
          if (course) {
            this.loadCourseSubjects(course.id);
          }
        },
        error: (err) => {
          this.assignSubmitting.set(false);
          this.assignError.set(getApiErrorMessage(err, 'No se pudo crear la asignación docente.'));
        },
      });
  }

  private loadSubjectOptions(): void {
    this.enrollment
      .listSubjects({ page: 1, page_size: 100 })
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (page: Page<SubjectResponse>) => this.subjectCatalog.set(page.items),
      });
  }

  /// Cuenta las secciones hermanas del mismo año y nivel.
  private loadSiblings(course: CourseResponse): void {
    this.enrollment
      .listCourses({
        school_year_id: course.school_year_id,
        academic_level_id: course.academic_level_id,
        page: 1,
        page_size: 100,
      })
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (page) => this.hasSiblings.set(page.total_items > 1),
        error: () => this.hasSiblings.set(false),
      });
  }

  protected stageLabel(subject: SubjectResponse): string {
    return subjectStageLabel(subject);
  }

  private subjectLabel(subject: SubjectResponse): string {
    return subject.code ? `${subject.code} · ${subject.name}` : subject.name;
  }

  private subjectOption(subject: SubjectResponse): SelectOption {
    return { value: subject.id, label: this.subjectLabel(subject) };
  }

  protected toggleOtherStages(event: Event): void {
    const checked = (event.target as HTMLInputElement).checked;
    this.showOtherStages.set(checked);
    const stillVisible = this.subjectOptions().some(
      (option) => option.value === this.addForm.controls.subject_id.value,
    );
    if (!stillVisible) {
      this.addForm.controls.subject_id.setValue('');
    }
  }

  protected togglePropagateAdd(event: Event): void {
    this.propagateAdd.set((event.target as HTMLInputElement).checked);
  }

  protected togglePropagateEdit(event: Event): void {
    this.propagateEdit.set((event.target as HTMLInputElement).checked);
  }

  protected togglePropagateRemove(event: Event): void {
    this.propagateRemove.set((event.target as HTMLInputElement).checked);
  }

  private loadTeacherOptions(): void {
    if (!this.canReadEmployees()) {
      return;
    }
    this.directory
      .listEmployees({ employee_type: 'teacher', page: 1, page_size: 100 })
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (page) => {
          this.teacherOptions.set(
            page.items.map((e) => ({
              value: e.id,
              label: `${e.person.first_names} ${e.person.last_names}${e.employee_code ? ` (${e.employee_code})` : ''}`,
            })),
          );
        },
      });
  }
}
