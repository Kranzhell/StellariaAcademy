import { Component, DestroyRef, OnInit, computed, inject, input, signal } from '@angular/core';
import { FormControl, FormGroup, ReactiveFormsModule, Validators } from '@angular/forms';
import { takeUntilDestroyed } from '@angular/core/rxjs-interop';
import { ActivatedRoute, Router, RouterLink } from '@angular/router';

import { getApiErrorMessage } from '@core/errors/api-error';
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

const EBRA_OPTIONS: readonly QualitativeEbra[] = ['E', 'B', 'R', 'A'];

const DESCRIPTIVE_OPTIONS: ReadonlyArray<{ value: DescriptiveProgress; label: string }> = [
  { value: 'initiated', label: 'Iniciado' },
  { value: 'in_progress', label: 'En proceso' },
  { value: 'consolidated', label: 'Consolidado' },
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
  imports: [RouterLink, ReactiveFormsModule],
  templateUrl: './gradebook.component.html',
  styleUrl: './gradebook.component.scss',
})
export class GradebookComponent implements OnInit {
  private readonly grading = inject(GradingService);
  private readonly scope = inject(GradingScopeService);
  private readonly route = inject(ActivatedRoute);
  private readonly router = inject(Router);
  private readonly destroyRef = inject(DestroyRef);

  /** Input alternativo cuando la ruta no se carga con query params. */
  readonly courseSubjectId = input<string | null>(null);
  readonly termId = input<string | null>(null);

  protected readonly payload = signal<GradebookResponse | null>(null);
  protected readonly grades = signal<GradeResponse[]>([]);
  protected readonly loading = signal(false);
  protected readonly errorMessage = signal<string | null>(null);
  protected readonly saveError = signal<string | null>(null);
  protected readonly savingKey = signal<string | null>(null);
  protected readonly cellControls = signal<Map<string, FormControl<string>>>(new Map());

  protected readonly ebraOptions = EBRA_OPTIONS;
  protected readonly descriptiveOptions = DESCRIPTIVE_OPTIONS;

  // ── Selectores de la cabecera ────────────────────────────────────────────
  protected readonly courseOptions = signal<SelectOption[]>([]);
  protected readonly allSubjectOptions = signal<ScopeSubject[]>([]);
  protected readonly subjectOptions = signal<SelectOption[]>([]);
  protected readonly termOptions = signal<SelectOption[]>([]);
  protected readonly selectedCourseId = signal('');
  protected readonly selectedCourseSubjectId = signal('');
  protected readonly selectedTermId = signal('');
  protected readonly showReadOnlySubjects = signal(false);
  protected readonly canWrite = computed(() => this.payload()?.can_write === true);

  /** Un lapso ausente en contratos antiguos se considera abierto. */
  protected readonly termOpen = computed(() => {
    const term = this.payload()?.term;
    if (!term) return true;
    return (term.is_open ?? true) || (term.force_open ?? false);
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
      validators: [Validators.required, Validators.maxLength(150)],
    }),
    description: new FormControl('', { nonNullable: true }),
    due_on: new FormControl('', { nonNullable: true }),
  });

  // ── Diálogo: editar indicador ────────────────────────────────────────────
  protected readonly editOpen = signal(false);
  protected readonly editingEvaluation = signal<EvaluationResponse | null>(null);
  protected readonly editError = signal<string | null>(null);
  protected readonly editForm = new FormGroup({
    title: new FormControl('', {
      nonNullable: true,
      validators: [Validators.required, Validators.maxLength(150)],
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

  ngOnInit(): void {
    const params = this.route.snapshot.queryParamMap;
    const csId = this.courseSubjectId() ?? params.get('course_subject_id');
    const termId = this.termId() ?? params.get('term_id');

    this.scope
      .courseOptions()
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe((courses) => {
        this.courseOptions.set(courses.map((course) => ({ value: course.id, label: course.label })));
      });

    if (csId && termId) {
      this.selectedCourseSubjectId.set(csId);
      this.selectedTermId.set(termId);
      this.loadGradebook(() => {
        const courseId = this.payload()?.course_subject.course_id;
        if (courseId) {
          this.selectedCourseId.set(courseId);
          this.loadScopeForCourse(courseId);
        }
      });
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

  private loadScopeForCourse(courseId: string): void {
    this.scope
      .courseSubjects(courseId)
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe((subjects) => {
        this.allSubjectOptions.set(subjects);
        this.subjectOptions.set(
          this.visibleSubjects().map((subject) => ({ value: subject.id, label: subject.label })),
        );
      });
    this.scope
      .terms(courseId)
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe((terms) => this.termOptions.set(terms));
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
    this.selectedCourseId.set(courseId);
    this.loadScopeForCourse(courseId);
    // Las opciones llegan de forma asíncrona: se eligen en la suscripción.
    this.scope
      .courseSubjects(courseId)
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe((subjects) => {
        const candidate = subjects.find((subject) => subject.can_write) ?? subjects[0];
        if (!candidate) return;
        this.selectedCourseSubjectId.set(candidate.id);
        this.selectedTermId.set(candidate.terms[0]?.id ?? this.selectedTermId());
        this.syncQueryParams();
        this.loadGradebook();
      });
  }

  protected onSubjectChange(courseSubjectId: string): void {
    this.selectedCourseSubjectId.set(courseSubjectId);
    const subject = this.allSubjectOptions().find((item) => item.id === courseSubjectId);
    const current = this.selectedTermId();
    if (subject && current && !subject.terms.some((term) => term.id === current)) {
      this.selectedTermId.set(subject.terms[0]?.id ?? '');
    }
    this.syncQueryParams();
    this.loadGradebook();
  }

  protected onTermChange(termId: string): void {
    this.selectedTermId.set(termId);
    this.syncQueryParams();
    this.loadGradebook();
  }

  private selectCourse(courseId: string, csId?: string, termId?: string | null): void {
    this.selectedCourseId.set(courseId);
    this.loadScopeForCourse(courseId);
    this.scope
      .courseSubjects(courseId)
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe((subjects) => {
        const candidate =
          subjects.find((subject) => subject.id === csId) ??
          subjects.find((subject) => subject.can_write) ??
          subjects[0];
        if (!candidate) return;
        this.selectedCourseSubjectId.set(candidate.id);
        this.selectedTermId.set(termId ?? candidate.terms[0]?.id ?? '');
        this.syncQueryParams();
        this.loadGradebook();
      });
  }

  private syncQueryParams(): void {
    const csId = this.selectedCourseSubjectId();
    const termId = this.selectedTermId();
    if (!csId || !termId) return;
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
    const name = [enrollment.first_names, enrollment.last_names]
      .filter((part): part is string => !!part)
      .join(' ');
    return name || enrollment.student_code || enrollmentId;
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
    return (
      grade.quantitative_grade ??
      grade.qualitative_ebra ??
      grade.descriptive_progress ??
      ''
    );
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
    return this.canWrite() && this.termOpen() && evaluation.status === 'published';
  }

  protected isSaving(enrollmentId: string, evaluationId: string): boolean {
    return this.savingKey() === `${enrollmentId}:${evaluationId}`;
  }

  protected saveCell(
    enrollmentId: string,
    evaluation: EvaluationResponse,
    rawValue: string,
  ): void {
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
    this.savingKey.set(key);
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
            grade.quantitative_grade ??
              grade.qualitative_ebra ??
              grade.descriptive_progress ??
              '',
            { emitEvent: false },
          );
          this.savingKey.set(null);
        },
        error: (err: { error?: { description?: string } }) => {
          this.revertCell(enrollmentId, evaluation.id);
          this.saveError.set(getApiErrorMessage(err, 'No se pudo guardar la nota.'));
          this.savingKey.set(null);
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
            grade
              ? (grade.quantitative_grade ??
                grade.qualitative_ebra ??
                grade.descriptive_progress ??
                '')
              : '',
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
      case 'quantitative_1_20': {
        const grade = Number(value);
        if (Number.isNaN(grade) || grade < 1 || grade > 20) return null;
        return { quantitative_grade: grade };
      }
      case 'qualitative_primary':
        if (!this.ebraOptions.includes(value as QualitativeEbra)) return null;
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
    this.createForm.reset({ title: '', description: '', due_on: '' });
    this.createOpen.set(true);
  }

  protected closeCreate(): void {
    this.createOpen.set(false);
  }

  protected submitCreate(): void {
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
        due_on: raw.due_on || undefined,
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
   * Primaria consolida en el backend al escribir notas y al cerrar el lapso;
   * Bachillerato también se calcula en servidor. Solo Preescolar requiere
   * que la docente redacte un resumen por estudiante.
   */
  protected consolidate(): void {
    const csId = this.selectedCourseSubjectId();
    const termId = this.selectedTermId();
    if (!csId || !termId || !this.termOpen()) return;
    if (this.regime() === 'descriptive') {
      this.openDescriptive(csId, termId);
    }
  }

  private openDescriptive(csId: string, termId: string): void {
    this.descriptiveError.set(null);
    this.descriptiveRows.set([]);
    this.grading
      .listTermResults(csId, { term_id: termId, page: 1, page_size: 100 })
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (existing) => {
          const summaries = new Map(
            existing.items.map((row) => [row.enrollment_id, row.descriptive_summary ?? '']),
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
    if (!csId || !termId || !this.descriptiveValid()) return;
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
}
