import { DOCUMENT } from '@angular/common';
import { Component, DestroyRef, OnInit, computed, inject, input, signal } from '@angular/core';
import { FormControl, FormGroup, ReactiveFormsModule, Validators } from '@angular/forms';
import { takeUntilDestroyed } from '@angular/core/rxjs-interop';
import { ActivatedRoute, Router, RouterLink } from '@angular/router';
import { catchError, forkJoin, map, of } from 'rxjs';

import { getApiErrorMessage } from '@core/errors/api-error';
import { Permission, Role } from '@core/auth/permissions';
import { SessionService } from '@core/session/session.service';
import { fetchAllPages } from '@core/utils/fetch-all-pages.util';
import { GradingService } from '@features/grading/grading.service';
import { GradingScopeService, ScopeSubject } from '@features/grading/grading-scope.service';
import {
  DescriptiveProgress,
  EvaluationResponse,
  GradeRequest,
  GradeResponse,
  GradebookResponse,
  QualitativeEbra,
  TermResultEntryInput,
} from '@features/grading/grading.types';
import { STAGE_LABEL } from '@features/enrollment/enrollment.types';
import { gradingRegimeLabel } from '@features/grading/utils/grading-presentation';
import { SelectOption } from '@shared/select/select.component';
import { IconComponent } from '@shared/icon/icon.component';
import { FormDialogComponent } from '@shared/form-dialog/form-dialog.component';
import { ConfirmDialogComponent } from '@shared/confirm-dialog/confirm-dialog.component';
import { GradeCellMenuComponent, GradeMenuOption } from './grade-cell-menu.component';
import { AuditSection, GradebookAuditSectionComponent } from './gradebook-audit-section.component';
import { trimmedRequired } from '@core/validators/form.validators';

/** Orden canónico EBRA: E → B → R → A (docs/design-system.md). */
const EBRA_OPTIONS: readonly GradeMenuOption[] = [
  { value: 'E', label: 'E · Excelente', badgeClass: 'stl-badge--grade-excelente' },
  { value: 'B', label: 'B · Bien', badgeClass: 'stl-badge--grade-bien' },
  { value: 'R', label: 'R · Regular', badgeClass: 'stl-badge--grade-regular' },
  { value: 'A', label: 'A · Aceptable', badgeClass: 'stl-badge--grade-aceptable' },
];

const DESCRIPTIVE_OPTIONS: readonly GradeMenuOption[] = [
  { value: 'initiated', label: 'Iniciado', badgeClass: 'stl-badge--progress-initiated' },
  { value: 'in_progress', label: 'En proceso', badgeClass: 'stl-badge--progress-in_progress' },
  { value: 'consolidated', label: 'Consolidado', badgeClass: 'stl-badge--progress-consolidated' },
];

interface DescriptiveRow {
  enrollmentId: string;
  label: string;
  control: FormControl<string>;
}

interface ConfirmDialog {
  title: string;
  message: string;
  confirmLabel: string;
  action: () => void;
}

/**
 * Planilla todo-en-uno: selección de curso/materia/lapso desde `my-scope`
 * (docente) o catálogos (roles globales), edición por celda, gestión de
 * indicadores en la propia grilla y cierre del lapso sin salir de la pantalla.
 */
@Component({
  selector: 'stl-gradebook',
  imports: [
    RouterLink,
    ReactiveFormsModule,
    IconComponent,
    GradeCellMenuComponent,
    FormDialogComponent,
    ConfirmDialogComponent,
    GradebookAuditSectionComponent,
  ],
  templateUrl: './gradebook.component.html',
  styleUrls: ['./gradebook.component.scss', './gradebook-dialogs.component.scss'],
})
export class GradebookComponent implements OnInit {
  private readonly grading = inject(GradingService);
  private readonly scope = inject(GradingScopeService);
  private readonly session = inject(SessionService);
  private readonly document = inject(DOCUMENT);
  private readonly route = inject(ActivatedRoute);
  private readonly router = inject(Router);
  private readonly destroyRef = inject(DestroyRef);
  /** Descarta respuestas de contexto de un curso ya abandonado. */
  private loadGeneration = 0;

  /** Inputs alternativos cuando la ruta no se carga con query params. */
  readonly courseSubjectId = input<string | null>(null);
  readonly termId = input<string | null>(null);
  readonly courseId = input<string | null>(null);

  protected readonly payload = signal<GradebookResponse | null>(null);
  protected readonly grades = signal<GradeResponse[]>([]);
  /** Densidad local de la matriz: solo cambia padding, nunca datos ni selects. */
  protected readonly compact = signal(false);
  protected readonly loading = signal(false);
  protected readonly errorMessage = signal<string | null>(null);
  /** Deep-link con materia pero sin lapsos configurados: aviso informativo. */
  protected readonly noTermsMessage = signal<string | null>(null);
  protected readonly saveError = signal<string | null>(null);
  /** Una entrada por celda en vuelo: permite guardar varias sin perder spinners. */
  protected readonly savingKeys = signal<ReadonlySet<string>>(new Set());
  protected readonly cellErrors = signal<ReadonlyMap<string, string>>(new Map());
  protected readonly cellControls = signal<Map<string, FormControl<string>>>(new Map());
  /** Todas las materias del curso cargadas para el lapso elegido (auditoría). */
  protected readonly auditSections = signal<AuditSection[]>([]);
  protected readonly auditLoading = signal(false);
  /** Deep-link original: conservado hasta que el usuario cambia curso o lapso. */
  private readonly deepLinkCourseSubjectId = signal<string | null>(null);
  private readonly courseYearById = signal<ReadonlyMap<string, string>>(new Map());
  private auditGeneration = 0;

  protected readonly ebraOptions = EBRA_OPTIONS;
  protected readonly descriptiveOptions = DESCRIPTIVE_OPTIONS;

  // ── Selectores de la cabecera ────────────────────────────────────────────
  protected readonly courseOptions = signal<SelectOption[]>([]);
  protected readonly allSubjectOptions = signal<ScopeSubject[]>([]);
  protected readonly subjectOptions = signal<SelectOption[]>([]);
  protected readonly termOptions = signal<Array<SelectOption & { is_open?: boolean }>>([]);
  protected readonly selectedCourseId = signal('');
  protected readonly selectedCourseSubjectId = signal('');
  protected readonly selectedTermId = signal('');
  protected readonly showReadOnlySubjects = signal(false);
  /** Dirección, Coordinación y Administración solo auditan la Planilla. */
  protected readonly auditMode = computed(() => {
    const role = this.session.role();
    return role !== null && role !== undefined && role !== Role.Teacher;
  });
  protected readonly canWrite = computed(
    () => !this.auditMode() && this.payload()?.can_write === true,
  );
  /** Con el año cerrado, el backend rechazaría cualquier escritura (409). */
  protected readonly yearClosed = computed(
    () => this.payload()?.school_year_status === 'closed',
  );
  /** Única compuerta de escritura: permiso, lapso abierto y año abierto. */
  protected readonly effectiveCanWrite = computed(
    () => this.canWrite() && this.termOpen() && !this.yearClosed(),
  );
  /** Cargas completas y borradores agregados de todas las materias del curso. */
  protected readonly auditLoad = computed(() => {
    const sections = this.auditSections();
    if (sections.length) {
      return sections.reduce(
        (total, section) => ({
          loaded: total.loaded + section.loaded,
          expected: total.expected + section.expected,
          drafts: total.drafts + section.drafts,
        }),
        { loaded: 0, expected: 0, drafts: 0 },
      );
    }
    const payload = this.payload();
    if (!payload) return { loaded: 0, expected: 0, drafts: 0 };
    return {
      loaded: payload.grades.length,
      expected: payload.evaluations.length * payload.enrollments.length,
      drafts: payload.draft_evaluations?.length ?? 0,
    };
  });

  /** Distribución EBRA en memoria sobre las notas vigentes ya cargadas. */
  protected readonly ebraCounts = computed(() => {
    const counts: Record<QualitativeEbra, number> = { E: 0, B: 0, R: 0, A: 0 };
    for (const grade of this.grades()) {
      if (grade.voided_at) continue;
      const letter = grade.qualitative_ebra;
      if (letter) counts[letter] += 1;
    }
    return counts;
  });

  /** Conteo equivalente para el régimen descriptivo de Preescolar. */
  protected readonly progressCounts = computed(() => {
    const counts: Record<DescriptiveProgress, number> = {
      initiated: 0,
      in_progress: 0,
      consolidated: 0,
    };
    for (const grade of this.grades()) {
      if (grade.voided_at) continue;
      const progress = grade.descriptive_progress;
      if (progress) counts[progress] += 1;
    }
    return counts;
  });

  /**
   * Estado del lapso seleccionado. Se resuelve contra las opciones del select
   * para que el badge nunca contradiga al selector mientras carga la planilla;
   * el payload solo manda cuando corresponde al lapso ya seleccionado (tiene
   * `force_open`, que el calendario no expone).
   */
  protected readonly termOpen = computed(() => {
    const termId = this.selectedTermId();
    if (!termId) return false;
    const term = this.payload()?.term;
    if (term?.id === termId) {
      return (term.is_open ?? true) || (term.force_open ?? false);
    }
    const option = this.termOptions().find((item) => item.value === termId);
    return option ? (option.is_open ?? true) : false;
  });

  protected readonly visibleSubjects = computed(() =>
    this.showReadOnlySubjects()
      ? this.allSubjectOptions()
      : this.allSubjectOptions().filter((subject) => subject.can_write),
  );

  /** Docente guía con un único curso: el curso queda como contexto fijo. */
  protected readonly hideCourseSelect = computed(
    () =>
      this.scope.isTeacher() &&
      !this.showReadOnlySubjects() &&
      this.courseOptions().length === 1,
  );

  /** Especialista con una única materia: la materia queda como contexto fijo. */
  protected readonly hideSubjectSelect = computed(() => {
    if (!this.scope.isTeacher()) return false;
    const subjectIds = new Set(
      this.allSubjectOptions()
        .filter((subject) => subject.can_write)
        .map((subject) => subject.subject_id),
    );
    return subjectIds.size === 1;
  });

  protected readonly selectedCourseLabel = computed(
    () =>
      this.courseOptions().find((course) => course.value === this.selectedCourseId())?.label ??
      '',
  );

  /** Lapso legible del selector, sin depender de la planilla ya cargada. */
  protected readonly selectedTermLabel = computed(() => {
    const fromOptions = this.termOptions().find((term) => term.value === this.selectedTermId());
    if (fromOptions) return fromOptions.label;
    const term = this.payload()?.term;
    return term ? `Lapso ${term.term_number}` : '';
  });

  /** «Ver materias de especialidad…» es exclusivo del Docente Guía. */
  protected readonly showReadOnlyToggle = computed(
    () => !this.auditMode() && this.scope.isHomeroom(),
  );

  protected readonly fixedSubjectLabel = computed(
    () => this.payload()?.course_subject.subject_name ?? '',
  );

  // ── Diálogo: nuevo indicador ─────────────────────────────────────────────
  protected readonly createOpen = signal(false);
  protected readonly createSubmitting = signal(false);
  protected readonly createError = signal<string | null>(null);
  protected readonly createForm = new FormGroup({
    title: new FormControl('', {
      nonNullable: true,
      validators: [Validators.required, Validators.maxLength(150), trimmedRequired],
    }),
    description: new FormControl('', { nonNullable: true }),
  });

  // ── Diálogo: editar indicador ────────────────────────────────────────────
  protected readonly editOpen = signal(false);
  protected readonly editingEvaluation = signal<EvaluationResponse | null>(null);
  protected readonly editError = signal<string | null>(null);
  protected readonly editForm = new FormGroup({
    title: new FormControl('', {
      nonNullable: true,
      validators: [Validators.required, Validators.maxLength(150), trimmedRequired],
    }),
    description: new FormControl('', { nonNullable: true }),
  });

  // ── Confirmación genérica y cierre descriptivo ───────────────────────────
  protected readonly confirmDialog = signal<ConfirmDialog | null>(null);
  protected readonly confirmSubmitting = signal(false);
  protected readonly confirmError = signal<string | null>(null);

  protected readonly descriptiveOpen = signal(false);
  protected readonly descriptiveSubmitting = signal(false);
  protected readonly descriptiveError = signal<string | null>(null);
  protected readonly descriptiveRows = signal<DescriptiveRow[]>([]);
  protected readonly descriptiveValid = computed(() => {
    const rows = this.descriptiveRows();
    return rows.length > 0 && rows.every((row) => row.control.value.trim().length > 0);
  });

  /** Observación descriptiva de una sola matrícula (mismo contrato, 1 entrada). */
  protected readonly observationEnrollmentId = signal<string | null>(null);
  protected readonly observationText = new FormControl('', { nonNullable: true });
  protected readonly observationSubmitting = signal(false);
  protected readonly observationError = signal<string | null>(null);

  // ── Diálogo: anular nota (absorbe el antiguo detalle de Notas) ────────────
  protected readonly voidFormId = 'void-grade-form';
  protected readonly voidOpen = signal(false);
  protected readonly voidSubmitting = signal(false);
  protected readonly voidError = signal<string | null>(null);
  protected readonly voidEnrollmentId = signal<string | null>(null);
  protected readonly voidEvaluation = signal<EvaluationResponse | null>(null);
  protected readonly voidForm = new FormGroup({
    void_reason: new FormControl('', {
      nonNullable: true,
      validators: [Validators.required],
    }),
  });
  /** Aviso efímero: la celda queda vacía y ya puede recibir una nota nueva. */
  protected readonly voidNotice = signal<string | null>(null);

  protected readonly stageLabel = computed(() => {
    const stage = this.payload()?.course_subject.course_stage;
    if (!stage) return '';
    return STAGE_LABEL[stage as keyof typeof STAGE_LABEL] ?? stage;
  });

  protected readonly regimeLabel = computed(() =>
    gradingRegimeLabel(this.payload()?.course_subject.grading_regime),
  );

  protected readonly regime = computed(
    () => this.payload()?.course_subject.grading_regime ?? '',
  );

  /** El boletín integral es solo de la guía y de los roles globales. */
  protected readonly canOpenReportCards = computed(
    () => !this.scope.isTeacher() || this.scope.isHomeroom(),
  );

  ngOnInit(): void {
    const params = this.route.snapshot.queryParamMap;
    const csId = this.courseSubjectId() ?? params.get('course_subject_id');
    const termId = this.termId() ?? params.get('term_id');
    const courseId = this.courseId() ?? params.get('course_id');

    this.scope
      .courseOptions()
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe((courses) => {
        this.courseOptions.set(
          courses.map((course) => ({
            value: course.id,
            label: course.label,
            group: course.group,
          })),
        );
        this.courseYearById.set(
          new Map(
            courses
              .filter((course) => course.school_year_id)
              .map((course) => [course.id, course.school_year_id as string]),
          ),
        );
      });

    if (csId && termId) {
      this.deepLinkCourseSubjectId.set(csId);
      this.openWith(csId, termId, courseId);
      return;
    }

    if (csId) {
      // Deep-link incompleto: conservar la materia y resolver el lapso
      // abierto desde el alcance en vez de descartar el `course_subject_id`.
      const openTermId = this.scope.openTermId(csId);
      if (openTermId) {
        this.deepLinkCourseSubjectId.set(csId);
        this.openWith(csId, openTermId, courseId);
      } else {
        this.selectedCourseSubjectId.set(csId);
        this.selectedTermId.set('');
        this.noTermsMessage.set('Este curso todavía no tiene lapsos configurados.');
      }
      return;
    }

    if (this.scope.isTeacher()) {
      this.scope
        .firstWritable()
        .pipe(takeUntilDestroyed(this.destroyRef))
        .subscribe((selection) => {
          if (!selection) {
            this.errorMessage.set('No tienes materias asignadas en el año activo.');
            return;
          }
          this.selectCourse(selection.course_id, selection.course_subject_id, selection.term_id);
        });
      return;
    }

    this.scope
      .courseOptions()
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe((courses) => {
        const first = courses[0];
        if (first) {
          this.selectCourse(first.id);
        }
      });
  }

  /** Abre la planilla con materia y lapso ya resueltos (deep-link o selector). */
  private openWith(csId: string, termId: string, courseId?: string | null): void {
    this.noTermsMessage.set(null);
    this.selectedCourseSubjectId.set(csId);
    this.selectedTermId.set(termId);

    // Con `course_id` en la URL no hace falta una primera planilla singular:
    // se cargan directamente todas las materias del curso.
    if (this.auditMode() && courseId) {
      this.loadCourseOptions(courseId, termId, csId, () =>
        this.loadAuditView(courseId, this.selectedTermId(), csId),
      );
      return;
    }

    this.loadGradebook(() => {
      const resolved = courseId ?? this.payload()?.course_subject.course_id;
      if (!resolved) return;
      // Sin `course_id` el gradebook singular solo se usa para resolver el
      // curso; su respuesta se reutiliza como semilla y no se pide dos veces.
      if (this.auditMode()) {
        this.loadCourseOptions(resolved, termId, csId, () =>
          this.loadAuditView(resolved, this.selectedTermId(), csId, this.payload() ?? undefined),
        );
      } else {
        this.loadCourseOptions(resolved, termId, csId, () => this.syncQueryParams());
      }
    });
  }

  /** Quita el anclaje del deep-link cuando el usuario elige otro curso o lapso. */
  private clearDeepLink(): void {
    this.deepLinkCourseSubjectId.set(null);
    this.auditSections.set([]);
  }

  /** Desplaza la vista hacia la materia solicitada por la URL. */
  private revealSubject(courseSubjectId: string): void {
    setTimeout(() => {
      this.document
        .getElementById(`audit-subject-${courseSubjectId}`)
        ?.scrollIntoView?.({ behavior: 'smooth', block: 'start' });
    });
  }

  /**
   * Carga todas las planillas del curso en paralelo con el endpoint actual y,
   * en una sola petición adicional, el resumen de auditoría para docente,
   * especialidad y contadores. Un fallo por materia no tumba el resto.
   */
  private loadAuditView(
    courseId: string,
    termId: string,
    focusCsId: string | null,
    seed?: GradebookResponse,
  ): void {
    const generation = ++this.auditGeneration;
    this.auditLoading.set(true);
    this.errorMessage.set(null);
    const subjects = this.allSubjectOptions();
    const schoolYearId = this.courseYearById().get(courseId) ?? null;

    const gradebooks$ = forkJoin(
      subjects.map((subject) => {
        if (subject.id === focusCsId && seed) {
          return of({ data: seed, error: null });
        }
        return this.grading.getGradebook(subject.id, termId).pipe(
          map((data) => ({ data, error: null })),
          catchError((err: { error?: { description?: string }; status?: number }) =>
            of({ data: null, error: getApiErrorMessage(err, 'No se pudo cargar la materia.') }),
          ),
        );
      }),
    );
    const summary$ = schoolYearId
      ? this.grading.getAuditSummary(schoolYearId, termId).pipe(catchError(() => of(null)))
      : of(null);

    forkJoin({ gradebooks: gradebooks$, summary: summary$ })
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe(({ gradebooks, summary }) => {
        if (generation !== this.auditGeneration) return;
        const metaRow = summary?.courses.find((course) => course.course_id === courseId);
        const metaByCs = new Map(
          (metaRow?.subjects ?? []).map((row) => [row.course_subject_id, row]),
        );
        const sections: AuditSection[] = subjects.map((subject, index) => {
          const result = gradebooks[index];
          const data = result?.data ?? null;
          const row = metaByCs.get(subject.id);
          return {
            courseSubjectId: subject.id,
            label: row?.subject_name ?? subject.label,
            isSpecialty: row?.is_specialty ?? subject.is_specialty ?? false,
            teacherName: row?.teacher_name ?? subject.teacher_name ?? null,
            loaded: row?.loaded_grades ?? data?.grades.length ?? 0,
            expected:
              row?.expected_grades ??
              (data ? data.evaluations.length * data.enrollments.length : 0),
            drafts: row?.draft_evaluations ?? data?.draft_evaluations.length ?? 0,
            data,
            error: result?.error ?? null,
          };
        });
        this.auditSections.set(sections);
        this.auditLoading.set(false);

        // La planilla singular sigue alimentando la cabecera y los diálogos,
        // pero en auditoría se elige la materia del deep-link si existe.
        const focus = sections.find((section) => section.courseSubjectId === focusCsId)?.data;
        const primary = focus ?? sections.find((section) => section.data)?.data ?? null;
        if (primary) {
          this.payload.set(primary);
          this.grades.set(primary.grades);
          this.cellControls.set(this.buildCellControls(primary));
        } else {
          this.errorMessage.set('No se pudo cargar ninguna materia del curso.');
        }
        if (focusCsId && sections.some((section) => section.courseSubjectId === focusCsId)) {
          this.revealSubject(focusCsId);
        }
      });
  }

  /**
   * Resuelve el lapso contra la misma lista que renderiza el `<select>`:
   * conserva el preferido si sigue existiendo y solo cae al abierto/primero
   * cuando el curso no lo ofrece. Nunca devuelve `''` si hay opciones.
   */
  private pickTerm(
    preferred: string | null | undefined,
    terms: readonly { value: string; is_open?: boolean }[],
  ): string {
    if (preferred && terms.some((term) => term.value === preferred)) {
      return preferred;
    }
    return terms.find((term) => term.is_open)?.value ?? terms[0]?.value ?? '';
  }

  /**
   * Carga materias y lapsos del curso en una sola pasada. Las opciones quedan
   * listas antes de resolver la selección, de modo que el lapso nunca se pierde
   * al cambiar de materia o de curso.
   */
  private loadCourseOptions(
    courseId: string,
    preferredTermId: string | null,
    csId?: string,
    onReady?: () => void,
  ): void {
    const generation = ++this.loadGeneration;
    this.selectedCourseId.set(courseId);
    forkJoin({
      subjects: this.scope.courseSubjects(courseId),
      terms: this.scope.terms(courseId),
    })
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe(({ subjects, terms }) => {
        if (generation !== this.loadGeneration) return;
        this.allSubjectOptions.set(subjects);
        this.termOptions.set(terms);
        this.syncSubjectOptions();
        const candidate =
          subjects.find((subject) => subject.id === csId) ??
          subjects.find((subject) => subject.can_write) ??
          subjects[0];
        if (candidate) {
          this.selectedCourseSubjectId.set(candidate.id);
        }
        this.selectedTermId.set(this.pickTerm(preferredTermId, terms));
        onReady?.();
      });
  }

  private syncSubjectOptions(): void {
    this.subjectOptions.set(
      this.visibleSubjects().map((subject) => ({ value: subject.id, label: subject.label })),
    );
  }

  protected toggleReadOnlySubjects(): void {
    this.showReadOnlySubjects.update((current) => !current);
    this.syncSubjectOptions();
  }

  protected onCourseChange(courseId: string): void {
    if (this.auditMode()) {
      this.clearDeepLink();
    }
    this.selectCourse(courseId);
  }

  protected onSubjectChange(courseSubjectId: string): void {
    this.selectedCourseSubjectId.set(courseSubjectId);
    // Los lapsos son del curso, no de la materia: se validan contra las opciones
    // visibles (los roles de oficina no reciben `terms` por materia).
    this.selectedTermId.set(this.pickTerm(this.selectedTermId(), this.termOptions()));
    this.syncQueryParams();
    this.loadGradebook();
  }

  protected onTermChange(termId: string): void {
    this.selectedTermId.set(termId);
    if (this.auditMode()) {
      this.clearDeepLink();
      this.syncQueryParams();
      this.loadAuditView(this.selectedCourseId(), termId, null);
      return;
    }
    this.syncQueryParams();
    this.loadGradebook();
  }

  private selectCourse(courseId: string, csId?: string, termId?: string | null): void {
    this.loadCourseOptions(courseId, termId ?? this.selectedTermId(), csId, () => {
      if (this.auditMode()) {
        this.loadAuditView(courseId, this.selectedTermId(), csId ?? null);
        return;
      }
      if (!this.selectedCourseSubjectId()) return;
      this.syncQueryParams();
      this.loadGradebook();
    });
  }

  private syncQueryParams(): void {
    // En auditoría solo el deep-link original conserva `course_subject_id`:
    // al cambiar de curso o lapso se elimina para no enfocar una materia vieja.
    const csId = this.auditMode()
      ? this.deepLinkCourseSubjectId()
      : this.selectedCourseSubjectId();
    const termId = this.selectedTermId();
    if (!termId) return;
    void this.router.navigate([], {
      relativeTo: this.route,
      queryParams: { course_subject_id: csId, term_id: termId },
      queryParamsHandling: 'merge',
      replaceUrl: true,
    });
  }

  private loadGradebook(afterLoad?: () => void): void {
    const csId = this.selectedCourseSubjectId();
    const termId = this.selectedTermId();
    if (!csId || !termId) return;
    this.noTermsMessage.set(null);
    this.voidNotice.set(null);
    this.loading.set(true);
    this.errorMessage.set(null);
    this.grading
      .getGradebook(csId, termId)
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (data) => {
          this.payload.set(data);
          this.grades.set(data.grades);
          this.cellControls.set(this.buildCellControls(data));
          this.loading.set(false);
          afterLoad?.();
        },
        error: (err: { error?: { description?: string }; status?: number }) => {
          this.errorMessage.set(
            err.status === 404
              ? 'La materia no está en tu alcance. Verifica tu asignación docente o tu rol de guía.'
              : getApiErrorMessage(err, 'No se pudo cargar el gradebook.'),
          );
          this.loading.set(false);
        },
      });
  }

  // ── Celdas ───────────────────────────────────────────────────────────────

  protected studentName(enrollmentId: string): string {
    const enrollment = this.payload()?.enrollments.find((row) => row.id === enrollmentId);
    if (!enrollment) return '—';
    const last = enrollment.last_names?.trim() ?? '';
    const first = enrollment.first_names?.trim() ?? '';
    return [last, first].filter(Boolean).join(', ') || enrollmentId;
  }

  protected gradeFor(enrollmentId: string, evaluationId: string): GradeResponse | undefined {
    return this.grades().find(
      (grade) =>
        grade.enrollment_id === enrollmentId && grade.evaluation_id === evaluationId,
    );
  }

  protected gradeValue(enrollmentId: string, evaluationId: string): string {
    const grade = this.gradeFor(enrollmentId, evaluationId);
    if (!grade) return '';
    return grade.qualitative_ebra ?? grade.descriptive_progress ?? '';
  }

  protected cellControl(enrollmentId: string, evaluationId: string): FormControl<string> {
    const key = this.cellKey(enrollmentId, evaluationId);
    const existing = this.cellControls().get(key);
    if (existing) return existing;
    const control = new FormControl('', { nonNullable: true });
    this.cellControls.update((current) => new Map(current).set(key, control));
    return control;
  }

  protected cellAriaLabel(enrollmentId: string, evaluation: EvaluationResponse): string {
    return `Nota de ${this.studentName(enrollmentId)} en ${evaluation.title}`;
  }

  protected canEdit(evaluation: EvaluationResponse): boolean {
    return this.effectiveCanWrite() && evaluation.status === 'published';
  }

  /**
   * «Anular nota» exige permiso de escritura, alcance real (no vista de guía),
   * año y lapso abiertos, indicador publicado y una nota vigente en la celda.
   */
  protected canVoid(enrollmentId: string, evaluation: EvaluationResponse): boolean {
    const payload = this.payload();
    const grade = this.gradeFor(enrollmentId, evaluation.id);
    return (
      this.session.can(Permission.GradeManage) &&
      this.effectiveCanWrite() &&
      payload?.via_homeroom_view !== true &&
      evaluation.status === 'published' &&
      !!grade &&
      !grade.voided_at
    );
  }

  protected openVoid(enrollmentId: string, evaluation: EvaluationResponse): void {
    this.voidEnrollmentId.set(enrollmentId);
    this.voidEvaluation.set(evaluation);
    this.voidError.set(null);
    this.voidNotice.set(null);
    this.voidForm.reset({ void_reason: '' });
    this.voidOpen.set(true);
  }

  protected closeVoid(): void {
    this.voidOpen.set(false);
  }

  protected submitVoid(): void {
    const enrollmentId = this.voidEnrollmentId();
    const evaluation = this.voidEvaluation();
    if (!enrollmentId || !evaluation) return;

    const reason = this.voidForm.controls.void_reason.value.trim();
    if (!reason) {
      this.voidForm.controls.void_reason.markAsTouched();
      this.voidError.set('Indica el motivo de la anulación.');
      this.focusVoidReason();
      return;
    }

    this.voidSubmitting.set(true);
    this.voidError.set(null);
    this.grading
      .voidGrade(evaluation.id, enrollmentId, { void_reason: reason })
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: () => {
          const key = this.cellKey(enrollmentId, evaluation.id);
          // El gradebook recarga con `list_valid_for_term`: la anulada no vuelve.
          // La celda queda vacía para que la recarga sea idéntica a este estado.
          this.grades.update((current) =>
            current.filter(
              (row) =>
                !(
                  row.enrollment_id === enrollmentId && row.evaluation_id === evaluation.id
                ),
            ),
          );
          this.cellControl(enrollmentId, evaluation.id).setValue('', { emitEvent: false });
          this.cellAttempts.delete(key);
          this.cellErrors.update((current) => {
            const next = new Map(current);
            next.delete(key);
            return next;
          });
          this.voidSubmitting.set(false);
          this.voidOpen.set(false);
          this.voidNotice.set('Nota anulada. Puedes registrar una nueva nota.');
        },
        error: (err: { status?: number }) => {
          this.voidSubmitting.set(false);
          this.voidError.set(
            err.status === 0
              ? 'No se pudo conectar con el servidor del colegio. Revisa la red local e inténtalo de nuevo (LAN).'
              : getApiErrorMessage(err, 'No se pudo anular la nota.'),
          );
        },
      });
  }

  private focusVoidReason(): void {
    setTimeout(() =>
      this.document
        .querySelector<HTMLElement>('[data-testid="void-reason"]')
        ?.focus(),
    );
  }

  protected isSaving(enrollmentId: string, evaluationId: string): boolean {
    return this.savingKeys().has(`${enrollmentId}:${evaluationId}`);
  }

  protected cellError(enrollmentId: string, evaluationId: string): string | null {
    return this.cellErrors().get(`${enrollmentId}:${evaluationId}`) ?? null;
  }

  /** Opciones del selector inline según el régimen de la materia. */
  protected get menuOptions(): readonly GradeMenuOption[] {
    return this.regime() === 'descriptive' ? DESCRIPTIVE_OPTIONS : EBRA_OPTIONS;
  }

  protected onCellSelected(
    enrollmentId: string,
    evaluation: EvaluationResponse,
    value: string,
  ): void {
    this.saveCell(enrollmentId, evaluation, value);
  }

  /** Último valor intentado por celda, incluso si la nota se revirtió al fallar. */
  private readonly cellAttempts = new Map<string, string>();

  /** Reintento de una celda: conserva el valor escrito y vuelve a enviarlo. */
  protected retryCell(enrollmentId: string, evaluationId: string): void {
    const evaluation = this.payload()?.evaluations.find((item) => item.id === evaluationId);
    const key = this.cellKey(enrollmentId, evaluationId);
    const value = this.cellAttempts.get(key) ?? this.cellControl(enrollmentId, evaluationId).value;
    if (evaluation && value) this.saveCell(enrollmentId, evaluation, value);
  }

  protected saveCell(
    enrollmentId: string,
    evaluation: EvaluationResponse,
    rawValue: string,
  ): void {
    if (this.yearClosed() || !this.canEdit(evaluation)) return;
    const key = this.cellKey(enrollmentId, evaluation.id);
    const value = rawValue.trim();
    if (!value) {
      this.revertCell(enrollmentId, evaluation.id);
      return;
    }
    const request = this.buildRequest(value);
    if (!request) {
      this.saveError.set('La nota no cumple el formato del régimen.');
      this.revertCell(enrollmentId, evaluation.id);
      return;
    }
    // Valor optimista: permite reintentar exactamente lo que el docente eligió.
    this.cellAttempts.set(key, value);
    this.cellControl(enrollmentId, evaluation.id).setValue(value, { emitEvent: false });
    this.savingKeys.update((current) => new Set(current).add(key));
    this.cellErrors.update((current) => {
      const next = new Map(current);
      next.delete(key);
      return next;
    });
    this.saveError.set(null);
    this.grading
      .upsertGrade(evaluation.id, enrollmentId, request)
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (grade) => {
          this.grades.update((current) => [
            ...current.filter(
              (row) =>
                !(
                  row.enrollment_id === grade.enrollment_id &&
                  row.evaluation_id === grade.evaluation_id
                ),
            ),
            grade,
          ]);
          this.cellControl(enrollmentId, evaluation.id).setValue(
            grade.qualitative_ebra ?? grade.descriptive_progress ?? '',
            { emitEvent: false },
          );
          this.savingKeys.update((current) => {
            const next = new Set(current);
            next.delete(key);
            return next;
          });
        },
        error: (err: { error?: { description?: string } }) => {
          this.revertCell(enrollmentId, evaluation.id);
          const message = getApiErrorMessage(err, 'No se pudo guardar la nota.');
          this.saveError.set(message);
          this.cellErrors.update((current) => new Map(current).set(key, message));
          this.savingKeys.update((current) => {
            const next = new Set(current);
            next.delete(key);
            return next;
          });
        },
      });
  }

  private cellKey(enrollmentId: string, evaluationId: string): string {
    return `${enrollmentId}:${evaluationId}`;
  }

  private buildCellControls(data: GradebookResponse): Map<string, FormControl<string>> {
    const map = new Map<string, FormControl<string>>();
    for (const enrollment of data.enrollments) {
      for (const evaluation of data.evaluations) {
        const key = this.cellKey(enrollment.id, evaluation.id);
        const grade = data.grades.find(
          (row) =>
            row.enrollment_id === enrollment.id && row.evaluation_id === evaluation.id,
        );
        map.set(
          key,
          new FormControl(
            grade ? (grade.qualitative_ebra ?? grade.descriptive_progress ?? '') : '',
            { nonNullable: true },
          ),
        );
      }
    }
    return map;
  }

  private revertCell(enrollmentId: string, evaluationId: string): void {
    this.cellControl(enrollmentId, evaluationId).setValue(
      this.gradeValue(enrollmentId, evaluationId),
      { emitEvent: false },
    );
  }

  private buildRequest(value: string): GradeRequest | null {
    switch (this.regime()) {
      case 'qualitative_primary':
        if (!this.ebraOptions.some((option) => option.value === value)) return null;
        return { qualitative_ebra: value as QualitativeEbra };
      case 'descriptive':
        if (!this.descriptiveOptions.some((option) => option.value === value)) return null;
        return { descriptive_progress: value as DescriptiveProgress };
      default:
        return null;
    }
  }

  // ── Indicadores: crear / editar / cerrar / borrar ────────────────────────

  protected openCreate(): void {
    this.createError.set(null);
    this.createForm.reset({ title: '', description: '' });
    this.createOpen.set(true);
  }

  protected closeCreate(): void {
    this.createOpen.set(false);
  }

  protected submitCreate(): void {
    if (this.yearClosed()) return;
    if (this.createForm.invalid) {
      this.createForm.markAllAsTouched();
      return;
    }
    const raw = this.createForm.getRawValue();
    const csId = this.selectedCourseSubjectId();
    const termId = this.selectedTermId();
    if (!csId || !termId) return;
    this.createSubmitting.set(true);
    this.createError.set(null);
    this.grading
      .createEvaluation(csId, {
        term_id: termId,
        title: raw.title.trim(),
        description: raw.description.trim() || undefined,
        auto_publish: true,
      })
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: () => {
          this.createSubmitting.set(false);
          this.createOpen.set(false);
          this.loadGradebook();
        },
        error: (err) => {
          this.createSubmitting.set(false);
          this.createError.set(getApiErrorMessage(err, 'No se pudo crear el indicador.'));
        },
      });
  }

  protected openEdit(evaluation: EvaluationResponse): void {
    this.editingEvaluation.set(evaluation);
    this.editError.set(null);
    this.editForm.reset({
      title: evaluation.title,
      description: evaluation.description ?? '',
    });
    this.editOpen.set(true);
  }

  protected closeEdit(): void {
    this.editOpen.set(false);
  }

  protected submitEdit(): void {
    if (this.yearClosed()) return;
    const evaluation = this.editingEvaluation();
    if (!evaluation || this.editForm.invalid) {
      this.editForm.markAllAsTouched();
      return;
    }
    const raw = this.editForm.getRawValue();
    this.grading
      .updateEvaluation(evaluation.id, {
        title: raw.title.trim(),
        description: raw.description.trim() || null,
      })
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: () => {
          this.editOpen.set(false);
          this.loadGradebook();
        },
        error: (err) => this.editError.set(getApiErrorMessage(err, 'No se pudo editar el indicador.')),
      });
  }

  protected requestClose(evaluation: EvaluationResponse): void {
    if (this.yearClosed()) return;
    this.confirmError.set(null);
    this.confirmDialog.set({
      title: 'Cerrar indicador',
      message: `Al cerrar «${evaluation.title}» no se podrán cargar ni corregir notas en esa columna.`,
      confirmLabel: 'Cerrar indicador',
      action: () =>
        this.grading.updateEvaluation(evaluation.id, { status: 'closed' }).subscribe({
          next: () => {
            this.confirmDialog.set(null);
            this.loadGradebook();
          },
          error: (err) => this.confirmError.set(getApiErrorMessage(err, 'No se pudo cerrar el indicador.')),
        }),
    });
  }

  protected requestDelete(evaluation: EvaluationResponse): void {
    if (this.yearClosed()) return;
    this.confirmError.set(null);
    this.confirmDialog.set({
      title: 'Eliminar indicador',
      message: `¿Eliminar «${evaluation.title}»? Si ya tiene notas, el sistema lo conservará y podrás cerrarlo.`,
      confirmLabel: 'Eliminar indicador',
      action: () =>
        this.grading.deleteEvaluation(evaluation.id).subscribe({
          next: () => {
            this.confirmDialog.set(null);
            this.loadGradebook();
          },
          error: (err: { status?: number; error?: { error?: string } }) => {
            this.confirmError.set(
              err.status === 409
                ? 'Este indicador ya tiene notas: ciérralo en lugar de eliminarlo.'
                : getApiErrorMessage(err, 'No se pudo eliminar el indicador.'),
            );
          },
        }),
    });
  }

  protected confirm(): void {
    const dialog = this.confirmDialog();
    if (!dialog) return;
    this.confirmSubmitting.set(true);
    dialog.action();
    this.confirmSubmitting.set(false);
  }

  protected cancelConfirm(): void {
    this.confirmDialog.set(null);
  }

  // ── Observaciones del lapso (solo Preescolar) ────────────────────────────

  /**
   * Primaria consolida en el backend al escribir notas y al cerrar el lapso.
   * Solo Preescolar requiere que la docente redacte un resumen por estudiante.
   */
  protected consolidate(): void {
    const csId = this.selectedCourseSubjectId();
    const termId = this.selectedTermId();
    if (!csId || !termId || !this.effectiveCanWrite()) return;
    if (this.regime() === 'descriptive') {
      this.openDescriptive(csId, termId);
    }
  }

  private openDescriptive(csId: string, termId: string): void {
    this.descriptiveError.set(null);
    this.descriptiveRows.set([]);
    fetchAllPages((page) => this.grading.listTermResults(csId, { term_id: termId, page }))
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (existing) => {
          const summaries = new Map(
            existing.map((row) => [row.enrollment_id, row.descriptive_summary ?? '']),
          );
          const rows: DescriptiveRow[] = (this.payload()?.enrollments ?? [])
            .filter((enrollment) => enrollment.status === 'active')
            .map((enrollment) => ({
              enrollmentId: enrollment.id,
              label: this.studentName(enrollment.id),
              control: new FormControl(summaries.get(enrollment.id) ?? '', { nonNullable: true }),
            }));
          for (const row of rows) {
            row.control.valueChanges
              .pipe(takeUntilDestroyed(this.destroyRef))
              .subscribe(() => this.descriptiveRows.update((current) => [...current]));
          }
          this.descriptiveRows.set(rows);
          this.descriptiveOpen.set(true);
        },
        error: (err) =>
          this.descriptiveError.set(getApiErrorMessage(err, 'No se pudieron cargar los resúmenes.')),
      });
  }

  protected submitDescriptive(): void {
    const csId = this.selectedCourseSubjectId();
    const termId = this.selectedTermId();
    if (!csId || !termId || !this.effectiveCanWrite()) return;
    if (!this.descriptiveValid()) {
      const first = this.descriptiveRows().find((row) => !row.control.value.trim());
      first?.control.markAsTouched();
      this.descriptiveError.set('Completa la observación de todos los estudiantes antes de guardar.');
      setTimeout(() =>
        this.document
          .querySelector<HTMLElement>(`[data-descriptive-row="${first?.enrollmentId ?? ''}"]`)
          ?.focus(),
      );
      return;
    }
    const results: TermResultEntryInput[] = this.descriptiveRows().map((row) => ({
      enrollment_id: row.enrollmentId,
      descriptive_summary: row.control.value.trim(),
    }));
    this.descriptiveSubmitting.set(true);
    this.descriptiveError.set(null);
    this.grading
      .calculateTermResults(csId, termId, { results })
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: () => {
          this.descriptiveSubmitting.set(false);
          this.descriptiveOpen.set(false);
          this.loadGradebook();
        },
        error: (err) => {
          this.descriptiveSubmitting.set(false);
          this.descriptiveError.set(getApiErrorMessage(err, 'No se pudo cerrar el lapso.'));
        },
      });
  }

  protected closeDescriptive(): void {
    this.descriptiveOpen.set(false);
  }

  // ── Observación por celda (Preescolar) ───────────────────────────────────

  /** Contrato existente: el resumen por estudiante vive en `term_results`. */
  protected observationFor(enrollmentId: string): string {
    return (
      this.payload()
        ?.term_results.find((row) => row.enrollment_id === enrollmentId)
        ?.descriptive_summary ?? ''
    );
  }

  protected openObservation(enrollmentId: string): void {
    this.observationEnrollmentId.set(enrollmentId);
    this.observationText.setValue(this.observationFor(enrollmentId));
    this.observationError.set(null);
  }

  protected closeObservation(): void {
    this.observationEnrollmentId.set(null);
  }

  /**
   * Envía una sola entrada al endpoint de cálculo de lapso de Preescolar:
   * `calculate_descriptive` hace upsert solo de las entradas recibidas, así
   * que no altera las observaciones de los demás estudiantes ni el backend.
   */
  protected submitObservation(): void {
    const enrollmentId = this.observationEnrollmentId();
    const csId = this.selectedCourseSubjectId();
    const termId = this.selectedTermId();
    const summary = this.observationText.value.trim();
    if (!enrollmentId || !csId || !termId) return;
    if (!summary || summary.length > 2000) {
      this.observationError.set('La observación debe tener entre 1 y 2000 caracteres.');
      return;
    }
    this.observationSubmitting.set(true);
    this.observationError.set(null);
    this.grading
      .calculateTermResults(csId, termId, {
        results: [{ enrollment_id: enrollmentId, descriptive_summary: summary }],
      })
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: () => {
          this.observationSubmitting.set(false);
          this.observationEnrollmentId.set(null);
          this.loadGradebook();
        },
        error: (err) => {
          this.observationSubmitting.set(false);
          this.observationError.set(
            getApiErrorMessage(err, 'No se pudo guardar la observación.'),
          );
        },
      });
  }
}
