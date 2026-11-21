import { Component, DestroyRef, inject, signal } from '@angular/core';
import { RouterLink } from '@angular/router';
import { FormControl, FormGroup, ReactiveFormsModule, Validators } from '@angular/forms';
import { takeUntilDestroyed } from '@angular/core/rxjs-interop';

import {
  getApiErrorCode,
  getApiErrorMessage,
  getApiErrorStatus,
} from '@core/errors/api-error';
import {
  blobErrorDescription,
  downloadBlob,
  filenameFromDisposition,
} from '@core/utils/download-file.util';
import { fetchAllPages } from '@core/utils/fetch-all-pages.util';
import { EnrollmentService } from '@features/enrollment/enrollment.service';
import { GradingService } from '@features/grading/grading.service';
import { GradingScopeService } from '@features/grading/grading-scope.service';
import {
  AnnualResultSummary,
  ReportCardResponse,
  ReportCardSubject,
} from '@features/grading/grading.types';
import {
  annualStatusLabel,
  annualStatusTone,
  finalLetterLabel,
  finalLetterTone,
  quantitativeGradeTone,
} from '@features/grading/utils/grading-presentation';
import { SelectComponent, SelectOption } from '@shared/select/select.component';
import { IconComponent } from '@shared/icon/icon.component';

@Component({
  selector: 'stl-report-card',
  imports: [RouterLink, ReactiveFormsModule, SelectComponent, IconComponent],
  templateUrl: './report-card.component.html',
  styleUrl: './report-card.component.scss',
})
export class ReportCardComponent {
  private readonly grading = inject(GradingService);
  private readonly enrollment = inject(EnrollmentService);
  private readonly scope = inject(GradingScopeService);
  private readonly destroyRef = inject(DestroyRef);

  protected readonly courseOptions = signal<SelectOption[]>([]);
  protected readonly enrollmentOptions = signal<SelectOption[]>([]);
  protected readonly termOptions = signal<SelectOption[]>([]);
  protected readonly report = signal<ReportCardResponse | null>(null);
  protected readonly loading = signal(false);
  protected readonly errorMessage = signal<string | null>(null);
  protected readonly downloadingStudent = signal(false);
  protected readonly downloadingSection = signal(false);
  protected readonly downloadError = signal<string | null>(null);

  protected readonly form = new FormGroup({
    course_id: new FormControl('', { nonNullable: true, validators: [Validators.required] }),
    enrollment_id: new FormControl('', { nonNullable: true, validators: [Validators.required] }),
    term_id: new FormControl('', { nonNullable: true, validators: [Validators.required] }),
  });

  constructor() {
    this.scope
      .reportCardCourseOptions()
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (courses) => {
          this.courseOptions.set(courses.map((course) => ({ value: course.id, label: course.label })));
          if (this.scope.isTeacher() && courses.length === 1) {
            this.form.controls.course_id.setValue(courses[0].id, { emitEvent: false });
            this.loadEnrollments(courses[0].id);
            this.loadTerms(courses[0].id);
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
        this.report.set(null);
        this.errorMessage.set(null);
        this.downloadError.set(null);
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
      .subscribe(() => this.downloadError.set(null));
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

  protected downloadSectionPdf(): void {
    const courseId = this.form.controls.course_id.value;
    const termId = this.form.controls.term_id.value;
    if (!courseId || !termId) {
      this.form.markAllAsTouched();
      return;
    }
    this.downloadingSection.set(true);
    this.downloadError.set(null);
    this.grading
      .downloadCourseReportCardsPdf(courseId, termId)
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (response) => {
          this.downloadingSection.set(false);
          downloadBlob(
            response.body ?? new Blob(),
            filenameFromDisposition(response.headers.get('Content-Disposition')) ??
              `boletines-seccion-${courseId}-lapso.pdf`,
          );
        },
        error: async (err: unknown) => {
          this.downloadingSection.set(false);
          this.downloadError.set(
            await blobErrorDescription(err, 'No se pudieron generar los boletines en PDF.'),
          );
        },
      });
  }

  protected sortedSubjects(report: ReportCardResponse): ReportCardSubject[] {
    return [...report.subjects].sort((left, right) => {
      const order = (left.report_card_order ?? Number.MAX_SAFE_INTEGER) -
        (right.report_card_order ?? Number.MAX_SAFE_INTEGER);
      return order !== 0 ? order : left.subject_name.localeCompare(right.subject_name, 'es');
    });
  }

  protected studentName(report: ReportCardResponse): string {
    return [report.student.first_names, report.student.last_names].join(' ');
  }

  /// Código `EST-####` en fuente numérica tabular (Inter), separado del nombre.
  protected studentCode(report: ReportCardResponse): string {
    return report.student.student_code ?? '';
  }

  protected termValue(subject: ReportCardSubject, termId: string): string {
    const result = subject.term_results.find((term) => term.term_id === termId);
    if (!result) return '—';
    return (
      result.quantitative_final ??
      result.qualitative_ebra ??
      result.descriptive_summary ??
      '—'
    );
  }

  protected annualValue(annual: AnnualResultSummary | null): string {
    if (!annual) return '—';
    if (annual.final_grade !== null) return String(annual.final_grade);
    return annual.final_letter ?? '—';
  }

  protected annualTone(annual: AnnualResultSummary | null): string {
    if (!annual) return 'bg-(--stl-sunken) text-(--stl-ink-muted)';
    if (annual.final_grade !== null) return quantitativeGradeTone(String(annual.final_grade));
    if (annual.final_letter) return finalLetterTone(annual.final_letter);
    return 'bg-(--stl-sunken) text-(--stl-ink-muted)';
  }

  protected annualStatus(annual: AnnualResultSummary | null): string {
    return annual ? annualStatusLabel(annual.status) : 'Sin cerrar';
  }

  protected annualStatusTone(annual: AnnualResultSummary | null): string {
    return annual
      ? annualStatusTone(annual.status)
      : 'bg-(--stl-sunken) text-(--stl-ink-muted)';
  }

  protected integralLabel(report: ReportCardResponse): string {
    return report.integral_letter ? finalLetterLabel(report.integral_letter) : '';
  }

  protected integralTone(report: ReportCardResponse): string {
    return report.integral_letter
      ? finalLetterTone(report.integral_letter)
      : 'bg-(--stl-sunken) text-(--stl-ink-muted)';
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

  private loadEnrollments(courseId: string): void {
    fetchAllPages((page: number) =>
      this.enrollment.listEnrollments({ course_id: courseId, page }),
    )
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (rows) => {
          this.enrollmentOptions.set(
            rows.map((row) => ({
              value: row.id,
              label: row.student?.student_code ?? row.id,
            })),
          );
        },
      });
  }
}
