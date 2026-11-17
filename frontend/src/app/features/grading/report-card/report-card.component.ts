import { Component, DestroyRef, inject, signal } from '@angular/core';
import { RouterLink } from '@angular/router';
import { FormControl, FormGroup, ReactiveFormsModule, Validators } from '@angular/forms';
import { takeUntilDestroyed } from '@angular/core/rxjs-interop';

import { getApiErrorCode, getApiErrorMessage } from '@core/errors/api-error';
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

@Component({
  selector: 'stl-report-card',
  imports: [RouterLink, ReactiveFormsModule, SelectComponent],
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
  protected readonly report = signal<ReportCardResponse | null>(null);
  protected readonly loading = signal(false);
  protected readonly errorMessage = signal<string | null>(null);

  protected readonly form = new FormGroup({
    course_id: new FormControl('', { nonNullable: true, validators: [Validators.required] }),
    enrollment_id: new FormControl('', { nonNullable: true, validators: [Validators.required] }),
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
          }
        },
      });

    this.form.controls.course_id.valueChanges
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe((courseId) => {
        this.form.controls.enrollment_id.setValue('', { emitEvent: false });
        this.enrollmentOptions.set([]);
        this.report.set(null);
        this.errorMessage.set(null);
        if (courseId) this.loadEnrollments(courseId);
      });
  }

  protected loadReportCard(): void {
    if (this.form.invalid) {
      this.form.markAllAsTouched();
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
        },
        error: (err: { status?: number; error?: { description?: string; error?: string } }) => {
          this.loading.set(false);
          this.report.set(null);
          const code = getApiErrorCode(err);
          if (code === 'report_card_incomplete') {
            this.errorMessage.set(
              'El boletín integral de Primaria requiere que todas las materias tengan sus 3 lapsos cerrados.',
            );
          } else if (err.status === 403) {
            this.errorMessage.set(
              'Solo el Docente de Aula / Profesor Guía del curso puede consultar este boletín.',
            );
          } else {
            this.errorMessage.set(getApiErrorMessage(err, 'No se pudo cargar el boletín.'));
          }
        },
      });
  }

  protected studentName(report: ReportCardResponse): string {
    const name = [report.student.first_names, report.student.last_names].join(' ');
    return report.student.student_code ? `${name} · ${report.student.student_code}` : name;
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
    if (!annual) return 'bg-(--color-surface-sunken) text-(--color-text-muted)';
    if (annual.final_grade !== null) return quantitativeGradeTone(String(annual.final_grade));
    if (annual.final_letter) return finalLetterTone(annual.final_letter);
    return 'bg-(--color-surface-sunken) text-(--color-text-muted)';
  }

  protected annualStatus(annual: AnnualResultSummary | null): string {
    return annual ? annualStatusLabel(annual.status) : 'Sin cerrar';
  }

  protected annualStatusTone(annual: AnnualResultSummary | null): string {
    return annual
      ? annualStatusTone(annual.status)
      : 'bg-(--color-surface-sunken) text-(--color-text-muted)';
  }

  protected integralLabel(report: ReportCardResponse): string {
    return report.integral_letter ? finalLetterLabel(report.integral_letter) : '';
  }

  protected integralTone(report: ReportCardResponse): string {
    return report.integral_letter
      ? finalLetterTone(report.integral_letter)
      : 'bg-(--color-surface-sunken) text-(--color-text-muted)';
  }

  private loadEnrollments(courseId: string): void {
    this.enrollment
      .listEnrollments({ course_id: courseId, page: 1, page_size: 100 })
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (page) => {
          this.enrollmentOptions.set(
            page.items.map((row) => ({
              value: row.id,
              label: row.student?.student_code ?? row.id,
            })),
          );
        },
      });
  }
}
