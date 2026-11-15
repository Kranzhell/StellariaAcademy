import { Component, DestroyRef, computed, effect, inject, input, signal } from '@angular/core';
import { Router, RouterLink } from '@angular/router';
import { takeUntilDestroyed } from '@angular/core/rxjs-interop';

import { getApiErrorStatus, getApiErrorMessage } from '@core/errors/api-error';
import { SessionService } from '@core/session/session.service';
import { Permission } from '@core/auth/permissions';
import { GradingService } from '@features/grading/grading.service';
import { EvaluationResponse, EvaluationStatus } from '@features/grading/grading.types';
import {
  evaluationStatusLabel,
  evaluationStatusTone,
  formatDate,
  formatDateTime,
} from '@features/grading/utils/grading-presentation';
import { ConfirmDialogComponent } from '@shared/confirm-dialog/confirm-dialog.component';
import { ToastService } from '@shared/toast/toast.service';

@Component({
  selector: 'stl-evaluation-detail',
  imports: [RouterLink, ConfirmDialogComponent],
  templateUrl: './evaluation-detail.component.html',
  styleUrl: './evaluation-detail.component.scss',
})
export class EvaluationDetailComponent {
  protected readonly id = input('');

  private readonly grading = inject(GradingService);
  private readonly session = inject(SessionService);
  private readonly router = inject(Router);
  private readonly destroyRef = inject(DestroyRef);
  private readonly toast = inject(ToastService);

  protected readonly evaluation = signal<EvaluationResponse | null>(null);
  protected readonly loading = signal(false);
  protected readonly loadError = signal<string | null>(null);
  protected readonly notFound = signal(false);

  protected readonly deleteOpen = signal(false);
  protected readonly deleteSubmitting = signal(false);
  protected readonly deleteError = signal<string | null>(null);
  protected readonly transitionSubmitting = signal(false);
  protected readonly transitionError = signal<string | null>(null);

  protected readonly canManage = computed(() =>
    this.session.hasPermission(Permission.EvaluationManage),
  );
  protected readonly canDelete = computed(() => this.evaluation()?.status === 'draft');

  constructor() {
    effect(() => {
      const id = this.id();
      if (id && this.evaluation()?.id !== id) {
        this.load(id);
      }
    });
  }

  protected load(id: string): void {
    this.loading.set(true);
    this.loadError.set(null);
    this.notFound.set(false);
    this.grading
      .getEvaluation(id)
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (e) => {
          this.evaluation.set(e);
          this.loading.set(false);
        },
        error: (err) => {
          if (getApiErrorStatus(err) === 404) {
            this.notFound.set(true);
          } else {
            this.loadError.set(getApiErrorMessage(err, 'No se pudo cargar la evaluación.'));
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


  protected statusLabel(s: EvaluationResponse['status']): string {
    return evaluationStatusLabel(s);
  }

  protected statusTone(s: EvaluationResponse['status']): string {
    return evaluationStatusTone(s);
  }

  protected dueOnLabel(e: EvaluationResponse): string {
    return formatDate(e.due_on);
  }

  protected publishedAtLabel(e: EvaluationResponse): string {
    return formatDateTime(e.published_at);
  }

  protected closedAtLabel(e: EvaluationResponse): string {
    return formatDateTime(e.closed_at);
  }

  protected createdAtLabel(e: EvaluationResponse): string {
    return formatDateTime(e.created_at);
  }

  protected changeStatus(status: EvaluationStatus): void {
    const current = this.evaluation();
    if (!current) return;
    this.transitionSubmitting.set(true);
    this.transitionError.set(null);
    this.grading
      .updateEvaluation(current.id, { status })
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (updated) => {
          this.evaluation.set(updated);
          this.transitionSubmitting.set(false);
        },
        error: (err) => {
          this.transitionSubmitting.set(false);
          this.transitionError.set(getApiErrorMessage(err, 'No se pudo cambiar el estado.'));
        },
      });
  }

  protected openDeleteDialog(): void {
    this.deleteError.set(null);
    this.deleteOpen.set(true);
  }

  protected closeDeleteDialog(): void {
    this.deleteOpen.set(false);
  }

  protected confirmDelete(): void {
    const e = this.evaluation();
    if (!e) return;
    this.deleteSubmitting.set(true);
    this.grading
      .deleteEvaluation(e.id)
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: () => {
          this.deleteSubmitting.set(false);
          this.deleteOpen.set(false);
          this.toast.success('Evaluación eliminada.');
          this.router.navigate(['/grading/evaluations']);
        },
        error: (err) => {
          this.deleteSubmitting.set(false);
          this.deleteError.set(getApiErrorMessage(err, 'No se pudo eliminar la evaluación.'));
        },
      });
  }
}
