import { Component, DestroyRef, computed, inject, input, OnInit, signal } from '@angular/core';
import { FormControl, ReactiveFormsModule } from '@angular/forms';
import { takeUntilDestroyed } from '@angular/core/rxjs-interop';
import { ActivatedRoute, RouterLink } from '@angular/router';

import { getApiErrorMessage } from '@core/errors/api-error';
import { GradingService } from '@features/grading/grading.service';
import {
  DescriptiveProgress,
  EvaluationResponse,
  GradeRequest,
  GradeResponse,
  GradebookResponse,
  QualitativeEbra,
} from '@features/grading/grading.types';
import { STAGE_LABEL } from '@features/enrollment/enrollment.types';
import { gradingRegimeLabel } from '@features/grading/utils/grading-presentation';

const EBRA_OPTIONS: readonly QualitativeEbra[] = ['E', 'B', 'R', 'A'];

const DESCRIPTIVE_OPTIONS: ReadonlyArray<{ value: DescriptiveProgress; label: string }> = [
  { value: 'initiated', label: 'Iniciado' },
  { value: 'in_progress', label: 'En proceso' },
  { value: 'consolidated', label: 'Consolidado' },
];

/**
 * Matriz editable del libro de calificaciones.
 *
 * Consume `GET /api/v1/gradebook` y edita cada celda con
 * `PUT /api/v1/evaluations/{id}/grades/{enrollment_id}`. La edición solo se
 * habilita con `can_write = true` (asignación activa del docente); la guía y
 * los roles administrativos ven la matriz en solo lectura.
 */
@Component({
  selector: 'stl-gradebook',
  imports: [RouterLink, ReactiveFormsModule],
  templateUrl: './gradebook.component.html',
  styleUrl: './gradebook.component.scss',
})
export class GradebookComponent implements OnInit {
  private readonly grading = inject(GradingService);
  private readonly route = inject(ActivatedRoute);
  private readonly destroyRef = inject(DestroyRef);

  /// Input alternativo cuando la ruta no se carga con `courseSubjectId` en
  /// la URL. El picker del home usa este input.
  readonly courseSubjectId = input<string | null>(null);
  readonly termId = input<string | null>(null);

  protected readonly payload = signal<GradebookResponse | null>(null);
  protected readonly grades = signal<GradeResponse[]>([]);
  protected readonly loading = signal(false);
  protected readonly errorMessage = signal<string | null>(null);
  protected readonly saveError = signal<string | null>(null);
  protected readonly savingKey = signal<string | null>(null);
  /** Control editable por celda; su valor se sincroniza con el servidor. */
  protected readonly cellControls = signal<Map<string, FormControl<string>>>(new Map());

  protected readonly ebraOptions = EBRA_OPTIONS;
  protected readonly descriptiveOptions = DESCRIPTIVE_OPTIONS;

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

  protected readonly termResultsByEnrollment = computed(() => {
    const map = new Map<string, string>();
    for (const result of this.payload()?.term_results ?? []) {
      map.set(
        result.enrollment_id,
        result.quantitative_final ??
          result.qualitative_ebra ??
          result.descriptive_summary ??
          '—',
      );
    }
    return map;
  });

  constructor() {
    // La suscripción se ata al ciclo de vida del componente via
    // `takeUntilDestroyed` con el `DestroyRef` inyectado, lo cual
    // funciona en cualquier contexto de inyección.
  }

  ngOnInit(): void {
    const routeParams = this.route.snapshot.queryParamMap;
    const csId = this.courseSubjectId() ?? routeParams.get('course_subject_id');
    const tId = this.termId() ?? routeParams.get('term_id');
    if (!csId || !tId) {
      this.errorMessage.set(
        'Faltan los parámetros course_subject_id y term_id en la URL.',
      );
      return;
    }
    this.loading.set(true);
    this.grading
      .getGradebook(csId, tId)
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (data) => {
          this.payload.set(data);
          this.grades.set(data.grades);
          this.cellControls.set(this.buildCellControls(data));
          this.loading.set(false);
        },
        error: (err: { error?: { description?: string }; status?: number }) => {
          if (err.status === 404) {
            this.errorMessage.set(
              'La materia no está en tu alcance. Si esperabas verla, verifica que tengas asignación docente o seas guía del curso.',
            );
          } else {
            this.errorMessage.set(getApiErrorMessage(err, 'No se pudo cargar el gradebook.'));
          }
          this.loading.set(false);
        },
      });
  }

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

  /** Control editable de la celda: refleja el último valor confirmado o tecleado. */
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
    return !!this.payload()?.can_write && evaluation.status === 'published';
  }

  protected isSaving(enrollmentId: string, evaluationId: string): boolean {
    return this.savingKey() === `${enrollmentId}:${evaluationId}`;
  }

  protected termResultFor(enrollmentId: string): string {
    return this.termResultsByEnrollment().get(enrollmentId) ?? '—';
  }

  protected saveCell(
    enrollmentId: string,
    evaluation: EvaluationResponse,
    rawValue: string,
  ): void {
    const key = this.cellKey(enrollmentId, evaluation.id);
    const value = rawValue.trim();
    if (!value) {
      // El backend no borra notas por vaciado: se restaura el valor vigente.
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
          // Revertir al último valor confirmado por el servidor.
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
}
