import { AsyncPipe, NgTemplateOutlet } from '@angular/common';
import { Component, DestroyRef, inject, signal } from '@angular/core';
import { FormControl, FormGroup, ReactiveFormsModule, Validators } from '@angular/forms';
import { takeUntilDestroyed } from '@angular/core/rxjs-interop';
import { ActivatedRoute } from '@angular/router';
import { catchError, combineLatest, map, of, shareReplay, tap } from 'rxjs';

import {
  getApiErrorCode,
  getApiErrorMessage,
  getApiErrorStatus,
} from '@core/errors/api-error';
import { SchoolBrandService } from '@core/nav/school-brand.service';
import {
  blobErrorDescription,
  downloadBlob,
  filenameFromDisposition,
} from '@core/utils/download-file.util';
import { fetchAllPages } from '@core/utils/fetch-all-pages.util';
import { AcademicCalendarService } from '@features/academic-calendar/academic-calendar.service';
import { EnrollmentService } from '@features/enrollment/enrollment.service';
import { GradingService } from '@features/grading/grading.service';
import { GradingScopeService } from '@features/grading/grading-scope.service';
import {
  AnnualResultSummary,
  DescriptiveProgress,
  ReportCardResponse,
  ReportCardSubject,
} from '@features/grading/grading.types';
import {
  annualStatusLabel,
  annualStatusTone,
  descriptiveProgressLabel,
  descriptiveProgressTone,
  finalLetterLabel,
  finalLetterTone,
  qualitativeGradeLabel,
  qualitativeGradeTone,
  quantitativeGradeTone,
} from '@features/grading/utils/grading-presentation';
import { ConfirmDialogComponent } from '@shared/confirm-dialog/confirm-dialog.component';
import { IconComponent } from '@shared/icon/icon.component';
import { SelectComponent, SelectOption } from '@shared/select/select.component';

// =============================================================================
// ReportCardComponent — FASE C / Bloque 6
// =============================================================================
// Selector ergonómico (año escolar activo, docente guía con un solo curso),
// documento con fidelidad estricta por régimen y lote con diálogo de
// confirmación. Sin píldoras de navegación: el shell ya las aporta.
// =============================================================================

const REGIME_QUALITATIVE = 'qualitative_primary';
const REGIME_DESCRIPTIVE = 'descriptive';
const REGIME_QUANTITATIVE = 'quantitative_1_20';

/**
 * Celda presentacional ya resuelta. El template solo decide qué dibujar según
 * `kind`, sin volver a calcular tonos ni inventar valores.
 */
interface ReportCell {
  readonly kind: 'empty' | 'ebra' | 'progress' | 'quant' | 'letter' | 'grade' | 'status';
  /** Texto visible (letra, número, etiqueta o `—`). */
  readonly value: string;
  /** Clases del badge del DS, o `null` cuando no aplica badge. */
  readonly tone: string | null;
  /** Observación/ayuda: texto descriptivo o descripción larga del literal. */
  readonly observation: string | null;
}

interface ReportRow {
  readonly subject: ReportCardSubject;
  readonly terms: readonly ReportCell[];
  readonly annual: ReportCell;
  readonly status: ReportCell;
}

@Component({
  selector: 'stl-report-card',
  imports: [
    AsyncPipe,
    NgTemplateOutlet,
    ReactiveFormsModule,
    SelectComponent,
    IconComponent,
    ConfirmDialogComponent,
  ],
  templateUrl: './report-card.component.html',
  styleUrl: './report-card.component.scss',
})
export class ReportCardComponent {
  private readonly grading = inject(GradingService);
  private readonly enrollment = inject(EnrollmentService);
  private readonly scope = inject(GradingScopeService);
  private readonly calendar = inject(AcademicCalendarService);
  private readonly route = inject(ActivatedRoute);
  private readonly destroyRef = inject(DestroyRef);

  /** El deep-link de «Mi Curso» se aplica una sola vez por instancia. */
  private deepLinkApplied = false;

  /** Identidad del plantel para el membrete del documento (AsyncPipe). */
  protected readonly brand$ = inject(SchoolBrandService).brand$;

  protected readonly courseOptions = signal<SelectOption[]>([]);
  protected readonly enrollmentOptions = signal<SelectOption[]>([]);
  protected readonly termOptions = signal<SelectOption[]>([]);
  protected readonly activeYearId = signal<string | null>(null);
  protected readonly fixedCourse = signal(false);
  protected readonly report = signal<ReportCardResponse | null>(null);
  protected readonly loading = signal(false);
  protected readonly errorMessage = signal<string | null>(null);
  protected readonly downloadingStudent = signal(false);
  protected readonly downloadingSection = signal(false);
  protected readonly downloadError = signal<string | null>(null);
  protected readonly totalEnrollments = signal<number | null>(null);
  protected readonly batchDialogOpen = signal(false);
  protected readonly submitting = signal(false);
  protected readonly batchDialogError = signal<string | null>(null);

  protected readonly form = new FormGroup({
    course_id: new FormControl('', { nonNullable: true, validators: [Validators.required] }),
    enrollment_id: new FormControl('', { nonNullable: true, validators: [Validators.required] }),
    term_id: new FormControl('', { nonNullable: true, validators: [Validators.required] }),
  });

  /** Año escolar activo: una sola petición compartida por instancia. */
  private readonly activeYear$ = this.calendar
    .listSchoolYears({ status: 'active', page: 1, page_size: 10 })
    .pipe(
      map((page) => page.items.find((year) => year.status === 'active')?.id ?? page.items[0]?.id ?? null),
      catchError(() => of(null)),
      shareReplay({ bufferSize: 1, refCount: false }),
    );

  constructor() {
    // Deep-link exacto desde «Mi Curso». Se lee del snapshot: la vista no
    // navega dentro del componente, así que basta con el valor inicial.
    const params = this.route.snapshot.queryParamMap;
    const deepLinkCourseId = params.get('course_id');
    const deepLinkEnrollmentId = params.get('enrollment_id');

    // El catálogo y el año activo llegan en cualquier orden: combineLatest
    // garantiza filtrar los cursos una vez conocido el año.
    combineLatest([this.scope.reportCardCourseOptions(), this.activeYear$])
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: ([courses, yearId]) => {
          this.activeYearId.set(yearId);
          const visible = yearId
            ? courses.filter((course) => course.school_year_id === yearId)
            : courses;
          this.courseOptions.set(
            visible.map((course) => ({ value: course.id, label: course.label })),
          );

          // El `course_id` de la URL gana a la preselección siempre que
          // pertenezca a los cursos visibles (ya recortados al año activo).
          // Un id ajeno se ignora sin romper el flujo normal.
          const deepLinkCourse =
            deepLinkCourseId && visible.some((course) => course.id === deepLinkCourseId)
              ? deepLinkCourseId
              : null;
          if (deepLinkCourse && !this.deepLinkApplied) {
            this.deepLinkApplied = true;
            if (this.scope.isTeacher() && visible.length === 1) {
              this.fixedCourse.set(true);
            }
            this.form.controls.course_id.setValue(deepLinkCourse, { emitEvent: false });
            this.loadEnrollments(deepLinkCourse, deepLinkEnrollmentId);
            this.loadTerms(deepLinkCourse);
            return;
          }

          if (this.scope.isTeacher() && visible.length === 1) {
            this.fixedCourse.set(true);
            this.form.controls.course_id.setValue(visible[0].id, { emitEvent: false });
            this.loadEnrollments(visible[0].id);
            this.loadTerms(visible[0].id);
          }
        },
      });

    this.form.controls.course_id.valueChanges
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe((courseId) => {
        this.form.controls.enrollment_id.setValue('', { emitEvent: false });
        this.form.controls.term_id.setValue('', { emitEvent: false });
        this.enrollmentOptions.set([]);
        this.termOptions.set([]);
        this.totalEnrollments.set(null);
        this.report.set(null);
        this.errorMessage.set(null);
        this.downloadError.set(null);
        this.batchDialogError.set(null);
        if (courseId) {
          this.loadEnrollments(courseId);
          this.loadTerms(courseId);
        }
      });

    this.form.controls.enrollment_id.valueChanges
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe((enrollmentId) => {
        this.report.set(null);
        this.errorMessage.set(null);
        if (enrollmentId) this.loadReportCard();
      });

    this.form.controls.term_id.valueChanges
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe(() => {
        this.downloadError.set(null);
        this.batchDialogError.set(null);
      });
  }

  protected loadReportCard(): void {
    if (!this.form.controls.course_id.value || !this.form.controls.enrollment_id.value) {
      return;
    }
    const enrollmentId = this.form.controls.enrollment_id.value;
    this.loading.set(true);
    this.errorMessage.set(null);
    this.grading
      .getReportCard(enrollmentId)
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (report) => {
          this.report.set(report);
          this.loading.set(false);
          if (!this.form.controls.term_id.value) {
            const current = report.terms.find((term) => term.is_open) ?? report.terms[0];
            if (current) {
              this.form.controls.term_id.setValue(current.id, { emitEvent: false });
            }
          }
        },
        error: (err: unknown) => {
          this.loading.set(false);
          this.report.set(null);
          const code = getApiErrorCode(err);
          if (code === 'report_card_incomplete') {
            this.errorMessage.set(
              'El boletín integral de Primaria requiere que todas las materias tengan sus 3 lapsos cerrados.',
            );
          } else if (getApiErrorStatus(err) === 403) {
            this.errorMessage.set(
              'Solo el Docente de Aula / Profesor Guía del curso puede consultar este boletín.',
            );
          } else {
            this.errorMessage.set(getApiErrorMessage(err, 'No se pudo cargar el boletín.'));
          }
        },
      });
  }

  protected downloadStudentPdf(): void {
    const enrollmentId = this.form.controls.enrollment_id.value;
    const termId = this.form.controls.term_id.value;
    if (!enrollmentId || !termId) {
      this.form.markAllAsTouched();
      return;
    }
    this.downloadingStudent.set(true);
    this.downloadError.set(null);
    this.grading
      .downloadReportCardPdf(enrollmentId, termId)
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (response) => {
          this.downloadingStudent.set(false);
          downloadBlob(
            response.body ?? new Blob(),
            filenameFromDisposition(response.headers.get('Content-Disposition')) ??
              `boletin-${enrollmentId}-lapso.pdf`,
          );
        },
        error: async (err: unknown) => {
          this.downloadingStudent.set(false);
          this.downloadError.set(
            await blobErrorDescription(err, 'No se pudo generar el boletín en PDF.'),
          );
        },
      });
  }

  protected enrollmentCount(): number {
    return this.totalEnrollments() ?? 0;
  }

  protected openBatchDialog(): void {
    const courseId = this.form.controls.course_id.value;
    const termId = this.form.controls.term_id.value;
    if (!courseId || !termId || this.enrollmentCount() === 0) {
      return;
    }
    this.batchDialogError.set(null);
    this.downloadError.set(null);
    this.batchDialogOpen.set(true);
  }

  protected onBatchDialogOpenChange(open: boolean): void {
    if (!open && !this.submitting()) {
      this.batchDialogOpen.set(false);
      this.batchDialogError.set(null);
    }
  }

  protected batchDialogMessage(): string {
    return `Se generarán ${this.enrollmentCount()} boletines del ${this.selectedTermLabel()} para la sección seleccionada.`;
  }

  protected confirmBatch(): void {
    if (this.submitting()) return;
    const courseId = this.form.controls.course_id.value;
    const termId = this.form.controls.term_id.value;
    if (!courseId || !termId) return;
    this.submitting.set(true);
    this.batchDialogError.set(null);
    this.grading
      .downloadCourseReportCardsPdf(courseId, termId)
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (response) => {
          this.submitting.set(false);
          this.batchDialogOpen.set(false);
          downloadBlob(
            response.body ?? new Blob(),
            filenameFromDisposition(response.headers.get('Content-Disposition')) ??
              `boletines-seccion-${courseId}-lapso.pdf`,
          );
        },
        error: async (err: unknown) => {
          this.submitting.set(false);
          this.batchDialogError.set(await this.actionableBatchError(err));
        },
      });
  }

  protected selectedTermLabel(): string {
    return (
      this.termOptions().find((option) => option.value === this.form.controls.term_id.value)
        ?.label ?? 'lapso seleccionado'
    );
  }

  /// Fidelidad por régimen: en Primaria jamás se filtra un número, aunque el
  /// backend envíe `general_average` en el payload.
  protected isQualitative(report: ReportCardResponse): boolean {
    return report.course.grading_regime === REGIME_QUALITATIVE;
  }

  protected isDescriptive(report: ReportCardResponse): boolean {
    return report.course.grading_regime === REGIME_DESCRIPTIVE;
  }

  protected isQuantitative(report: ReportCardResponse): boolean {
    return report.course.grading_regime === REGIME_QUANTITATIVE;
  }

  protected showGeneralAverage(report: ReportCardResponse): boolean {
    return this.isQuantitative(report) && !!report.general_average;
  }

  protected rows(report: ReportCardResponse): ReportRow[] {
    return this.sortedSubjects(report).map((subject) => ({
      subject,
      terms: report.terms.map((term) => this.termCell(report, subject, term)),
      annual: this.annualCell(report, subject.annual_result),
      status: this.statusCell(subject.annual_result),
    }));
  }

  protected studentName(report: ReportCardResponse): string {
    return [report.student.first_names, report.student.last_names].join(' ');
  }

  /// Código `EST-####` en fuente numérica tabular (Inter), separado del nombre.
  protected studentCode(report: ReportCardResponse): string {
    return report.student.student_code ?? '';
  }

  protected integralLabel(report: ReportCardResponse): string {
    return report.integral_letter ? finalLetterLabel(report.integral_letter) : '';
  }

  protected integralTone(report: ReportCardResponse): string {
    return report.integral_letter
      ? finalLetterTone(report.integral_letter)
      : 'stl-badge stl-badge--status-draft';
  }

  private termCell(
    report: ReportCardResponse,
    subject: ReportCardSubject,
    term: { id: string },
  ): ReportCell {
    const result = subject.term_results.find((entry) => entry.term_id === term.id);
    if (!result) return this.emptyCell();

    if (this.isQualitative(report)) {
      const letter = result.qualitative_ebra;
      return letter
        ? {
            kind: 'ebra',
            value: letter,
            tone: qualitativeGradeTone(letter),
            observation: qualitativeGradeLabel(letter),
          }
        : this.emptyCell();
    }

    if (this.isDescriptive(report)) {
      const summary = result.descriptive_summary?.trim() ?? '';
      if (!summary) return this.emptyCell();
      const progress = this.progressFromSummary(summary);
      return {
        kind: 'progress',
        value: progress ? descriptiveProgressLabel(progress) : '',
        tone: progress ? descriptiveProgressTone(progress) : null,
        observation: summary,
      };
    }

    const value = result.quantitative_final?.trim() ?? '';
    return value ? { kind: 'quant', value, tone: null, observation: null } : this.emptyCell();
  }

  private annualCell(
    report: ReportCardResponse,
    annual: AnnualResultSummary | null,
  ): ReportCell {
    if (!annual) return this.emptyCell();

    if (this.isQualitative(report)) {
      return annual.final_letter
        ? {
            kind: 'letter',
            value: annual.final_letter,
            tone: finalLetterTone(annual.final_letter),
            observation: finalLetterLabel(annual.final_letter),
          }
        : this.statusCell(annual);
    }

    if (this.isDescriptive(report)) {
      return this.statusCell(annual);
    }

    const value = (annual.final_grade !== null
      ? String(annual.final_grade)
      : annual.regular_grade ?? ''
    ).trim();
    return value
      ? { kind: 'grade', value, tone: quantitativeGradeTone(value), observation: null }
      : this.statusCell(annual);
  }

  private statusCell(annual: AnnualResultSummary | null): ReportCell {
    if (!annual) return this.emptyCell();
    return {
      kind: 'status',
      value: annualStatusLabel(annual.status),
      tone: annualStatusTone(annual.status),
      observation: null,
    };
  }

  private emptyCell(): ReportCell {
    return { kind: 'empty', value: '—', tone: null, observation: null };
  }

  /// El backend persiste `descriptive_summary` como texto libre; solo cuando
  /// coincide con un token del contrato se muestra el badge de progreso.
  private progressFromSummary(summary: string): DescriptiveProgress | null {
    const value = summary.toLowerCase();
    if (value === 'initiated') return 'initiated';
    if (value === 'in_progress') return 'in_progress';
    if (value === 'consolidated') return 'consolidated';
    return null;
  }

  private async actionableBatchError(err: unknown): Promise<string> {
    const detail = await blobErrorDescription(err, 'No se pudieron generar los boletines en PDF.');
    const code = getApiErrorCode(err);
    const status = getApiErrorStatus(err);
    if (code === 'course_no_active_enrollments') {
      return `${detail} Revisa las matrículas activas del curso y vuelve a intentar.`;
    }
    if (status === 0) {
      return `${detail} Revisa la conexión LAN del plantel y vuelve a intentar.`;
    }
    if (status === 409) {
      return `${detail} Ajusta el curso o el lapso y vuelve a intentar.`;
    }
    return `${detail} Puedes reintentar sin cerrar este diálogo.`;
  }

  private sortedSubjects(report: ReportCardResponse): ReportCardSubject[] {
    return [...report.subjects].sort((left, right) => {
      const order =
        (left.report_card_order ?? Number.MAX_SAFE_INTEGER) -
        (right.report_card_order ?? Number.MAX_SAFE_INTEGER);
      return order !== 0 ? order : left.subject_name.localeCompare(right.subject_name, 'es');
    });
  }

  private loadTerms(courseId: string): void {
    this.scope
      .terms(courseId)
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (terms) => {
          this.termOptions.set(terms.map((term) => ({ value: term.value, label: term.label })));
          const current = terms.find((term) => term.is_open) ?? terms[0];
          this.form.controls.term_id.setValue(current?.value ?? '', { emitEvent: false });
        },
      });
  }

  private loadEnrollments(courseId: string, deepLinkEnrollmentId: string | null = null): void {
    this.enrollmentOptions.set([]);
    this.totalEnrollments.set(null);
    fetchAllPages((page: number) =>
      this.enrollment.listEnrollments({ course_id: courseId, page }).pipe(
        tap((result) => {
          if (page === 1) this.totalEnrollments.set(result.total_items);
        }),
      ),
    )
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (rows) => {
          this.enrollmentOptions.set(
            rows.map((row) => {
              const student = row.student;
              // El selector de matrícula se lee por persona, no por código:
              // "Apellidos, Nombres" con el código solo como último recurso.
              const names = [
                student?.last_names?.trim(),
                student?.first_names?.trim(),
              ]
                .filter(Boolean)
                .join(', ');
              return {
                value: row.id,
                label: names || student?.student_code || row.id,
              };
            }),
          );
          if (this.totalEnrollments() === null) this.totalEnrollments.set(rows.length);

          // La matrícula del deep-link solo se fija si está entre las opciones
          // del curso. `emitEvent: false` evita que `valueChanges` dispare un
          // segundo `loadReportCard()`: se hace una única llamada explícita.
          if (
            deepLinkEnrollmentId &&
            rows.some((row) => row.id === deepLinkEnrollmentId)
          ) {
            this.form.controls.enrollment_id.setValue(deepLinkEnrollmentId, {
              emitEvent: false,
            });
            this.loadReportCard();
          }
        },
        error: () => {
          this.enrollmentOptions.set([]);
          this.totalEnrollments.set(0);
        },
      });
  }
}
