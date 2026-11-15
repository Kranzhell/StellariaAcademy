import { Component, DestroyRef, computed, effect, inject, input, signal } from '@angular/core';
import { RouterLink } from '@angular/router';
import { FormControl, FormGroup, ReactiveFormsModule, Validators } from '@angular/forms';
import { takeUntilDestroyed } from '@angular/core/rxjs-interop';

import { getApiErrorStatus, getApiErrorMessage } from '@core/errors/api-error';
import { SessionService } from '@core/session/session.service';
import { Permission } from '@core/auth/permissions';
import { personDisplayName } from '@core/utils/person-name';
import { GradingService } from '@features/grading/grading.service';
import { AnnualResultResponse } from '@features/grading/grading.types';
import {
  annualStatusLabel,
  annualStatusTone,
  finalLetterLabel,
  finalLetterTone,
  formatDate,
  formatDateTime,
  quantitativeGradeTone,
} from '@features/grading/utils/grading-presentation';
import { DateInputComponent } from '@shared/date-input/date-input.component';
import { FormDialogComponent } from '@shared/form-dialog/form-dialog.component';
import { TextInputComponent } from '@shared/text-input/text-input.component';

@Component({
  selector: 'stl-annual-result-detail',
  imports: [RouterLink, ReactiveFormsModule, FormDialogComponent, TextInputComponent, DateInputComponent],
  templateUrl: './annual-result-detail.component.html',
  styleUrl: './annual-result-detail.component.scss',
})
export class AnnualResultDetailComponent {
  protected readonly id = input('');
  protected readonly remediationFormId = 'remediation-form';

  private readonly grading = inject(GradingService);
  private readonly session = inject(SessionService);
  private readonly destroyRef = inject(DestroyRef);

  protected readonly result = signal<AnnualResultResponse | null>(null);
  protected readonly loading = signal(false);
  protected readonly loadError = signal<string | null>(null);
  protected readonly notFound = signal(false);

  protected readonly canManage = computed(() =>
    this.session.hasPermission(Permission.GradeManage),
  );
  protected readonly canRemediate = computed(
    () =>
      this.canManage() &&
      this.result()?.status === 'in_remediation' &&
      !this.result()?.via_homeroom_view,
  );

  protected readonly remediationOpen = signal(false);
  protected readonly remediationSubmitting = signal(false);
  protected readonly remediationError = signal<string | null>(null);

  protected readonly remediationForm = new FormGroup({
    remediation_grade: new FormControl('', {
      nonNullable: true,
      validators: [Validators.required],
    }),
    remediation_date: new FormControl('', { nonNullable: true }),
    remediation_notes: new FormControl('', { nonNullable: true }),
  });

  constructor() {
    effect(() => {
      const id = this.id();
      if (id && this.result()?.id !== id) {
        this.load(id);
      }
    });
  }

  protected load(id: string): void {
    this.loading.set(true);
    this.loadError.set(null);
    this.notFound.set(false);
    this.grading
      .getAnnualResult(id)
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (result) => {
          this.result.set(result);
          this.loading.set(false);
        },
        error: (err) => {
          if (getApiErrorStatus(err) === 404) {
            this.notFound.set(true);
          } else {
            this.loadError.set(getApiErrorMessage(err, 'No se pudo cargar el resultado anual.'));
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

  protected statusLabel(result: AnnualResultResponse): string {
    return annualStatusLabel(result.status);
  }

  protected studentLabel(result: AnnualResultResponse): string {
    return personDisplayName(result.student?.first_names, result.student?.last_names);
  }

  protected subjectLabel(result: AnnualResultResponse): string {
    return result.subject_name ?? '—';
  }

  protected courseLabel(result: AnnualResultResponse): string {
    const course = result.course;
    if (!course) return '—';
    const level = course.academic_level_name ?? 'Curso';
    return `${level} · Sección ${course.section}`;
  }

  protected statusTone(result: AnnualResultResponse): string {
    return annualStatusTone(result.status);
  }

  protected finalLabel(result: AnnualResultResponse): string {
    if (result.final_grade !== null) {
      return String(result.final_grade);
    }
    return result.final_letter ?? '—';
  }

  protected finalTone(result: AnnualResultResponse): string {
    if (result.final_grade !== null) {
      return quantitativeGradeTone(String(result.final_grade));
    }
    if (result.final_letter) {
      return finalLetterTone(result.final_letter);
    }
    return 'bg-(--color-surface-sunken) text-(--color-text-muted)';
  }

  protected letterLabel(result: AnnualResultResponse): string {
    return result.final_letter ? finalLetterLabel(result.final_letter) : '—';
  }

  protected calculatedLabel(result: AnnualResultResponse): string {
    return formatDateTime(result.calculated_at);
  }

  protected closedAtLabel(result: AnnualResultResponse): string {
    return formatDateTime(result.closed_at);
  }

  protected remediationDateLabel(result: AnnualResultResponse): string {
    return formatDate(result.remediation_date);
  }

  // ── Reparación ────────────────────────────────────────────────────────────

  protected openRemediationDialog(): void {
    this.remediationError.set(null);
    this.remediationForm.reset({
      remediation_grade: '',
      remediation_date: '',
      remediation_notes: '',
    });
    this.remediationOpen.set(true);
  }

  protected closeRemediationDialog(): void {
    this.remediationOpen.set(false);
  }

  protected submitRemediation(): void {
    const current = this.result();
    if (!current) return;
    if (this.remediationForm.invalid) {
      this.remediationForm.markAllAsTouched();
      return;
    }
    const raw = this.remediationForm.getRawValue();
    const grade = Number(raw.remediation_grade);
    if (Number.isNaN(grade) || grade < 1 || grade > 20) {
      this.remediationError.set('La nota de reparación debe estar entre 1.00 y 20.00.');
      return;
    }
    this.remediationSubmitting.set(true);
    this.remediationError.set(null);
    this.grading
      .applyRemediation(current.id, {
        remediation_grade: grade,
        remediation_date: raw.remediation_date || undefined,
        remediation_notes: raw.remediation_notes.trim() || undefined,
      })
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (updated) => {
          this.result.set(updated);
          this.remediationSubmitting.set(false);
          this.remediationOpen.set(false);
        },
        error: (err: { error?: { description?: string } }) => {
          this.remediationSubmitting.set(false);
          this.remediationError.set(getApiErrorMessage(err, 'No se pudo registrar la reparación.'));
        },
      });
  }
}
