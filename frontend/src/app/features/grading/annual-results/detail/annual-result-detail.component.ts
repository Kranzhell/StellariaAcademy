import { Component, DestroyRef, effect, inject, input, signal } from '@angular/core';
import { RouterLink } from '@angular/router';
import { takeUntilDestroyed } from '@angular/core/rxjs-interop';

import { getApiErrorStatus, getApiErrorMessage } from '@core/errors/api-error';
import { personDisplayName } from '@core/utils/person-name';
import { GradingService } from '@features/grading/grading.service';
import { AnnualResultResponse } from '@features/grading/grading.types';
import {
  annualStatusLabel,
  annualStatusTone,
  finalLetterLabel,
  finalLetterTone,
  formatDateTime,
} from '@features/grading/utils/grading-presentation';
import { IconComponent } from '@shared/icon/icon.component';

@Component({
  selector: 'stl-annual-result-detail',
  imports: [RouterLink, IconComponent],
  templateUrl: './annual-result-detail.component.html',
  styleUrl: './annual-result-detail.component.scss',
})
export class AnnualResultDetailComponent {
  protected readonly id = input('');

  private readonly grading = inject(GradingService);
  private readonly destroyRef = inject(DestroyRef);

  protected readonly result = signal<AnnualResultResponse | null>(null);
  protected readonly loading = signal(false);
  protected readonly loadError = signal<string | null>(null);
  protected readonly notFound = signal(false);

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

  /** Solo Preescolar y Primaria: la definitiva es el literal A–E. */
  protected finalLabel(result: AnnualResultResponse): string {
    return result.final_letter ?? '—';
  }

  protected finalTone(result: AnnualResultResponse): string {
    return result.final_letter
      ? finalLetterTone(result.final_letter)
      : 'bg-(--color-surface-sunken) text-(--color-text-muted)';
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
}
