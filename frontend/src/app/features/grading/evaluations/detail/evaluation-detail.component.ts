import { Component, DestroyRef, computed, effect, inject, input, signal } from '@angular/core';
import { Router, RouterLink } from '@angular/router';
import { FormControl, FormGroup, ReactiveFormsModule, Validators } from '@angular/forms';
import { takeUntilDestroyed } from '@angular/core/rxjs-interop';

import { getApiErrorStatus, getApiErrorMessage } from '@core/errors/api-error';
import { SessionService } from '@core/session/session.service';
import { Permission } from '@core/auth/permissions';
import { GradingService } from '@features/grading/grading.service';
import {
  EvaluationResponse,
  EvaluationStatus,
  UpdateEvaluationRequest,
} from '@features/grading/grading.types';
import {
  evaluationStatusLabel,
  evaluationStatusTone,
  formatDate,
  formatDateTime,
} from '@features/grading/utils/grading-presentation';
import { ConfirmDialogComponent } from '@shared/confirm-dialog/confirm-dialog.component';
import { DateInputComponent } from '@shared/date-input/date-input.component';
import { FormDialogComponent } from '@shared/form-dialog/form-dialog.component';
import { TextInputComponent } from '@shared/text-input/text-input.component';
import { ToastService } from '@shared/toast/toast.service';

@Component({
  selector: 'stl-evaluation-detail',
  imports: [
    RouterLink,
    ReactiveFormsModule,
    ConfirmDialogComponent,
    DateInputComponent,
    FormDialogComponent,
    TextInputComponent,
  ],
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

  protected readonly editOpen = signal(false);
  protected readonly editSubmitting = signal(false);
  protected readonly editError = signal<string | null>(null);
  protected readonly editFormId = 'edit-evaluation-form';
  protected readonly editShowWeight = signal(false);
  protected readonly termWeightTotal = signal<number | null>(null);
  /** Solo el régimen cuantitativo (Bachillerato) lleva peso porcentual. */
  protected readonly isWeighted = computed(
    () => (this.evaluation()?.weight_percentage ?? null) !== null,
  );

  protected readonly transitionConfirmOpen = signal(false);
  protected readonly pendingStatus = signal<EvaluationStatus | null>(null);
  protected readonly transitionConfirmTitle = computed(() =>
    this.pendingStatus() === 'cancelled' ? 'Cancelar evaluación' : 'Cerrar evaluación',
  );
  protected readonly transitionConfirmLabel = computed(() =>
    this.pendingStatus() === 'cancelled' ? 'Cancelar evaluación' : 'Cerrar evaluación',
  );
  protected readonly transitionConfirmMessage = computed(() => {
    if (this.pendingStatus() === 'cancelled') {
      return 'Al cancelar la evaluación dejará de contar para el lapso y no podrá reabrirse. ¿Deseas continuar?';
    }
    return 'Al cerrar la evaluación no se podrán registrar ni corregir notas en ella. ¿Deseas continuar?';
  });

  protected readonly editForm = new FormGroup({
    title: new FormControl('', {
      nonNullable: true,
      validators: [Validators.required, Validators.maxLength(150)],
    }),
    description: new FormControl('', { nonNullable: true }),
    weight_percentage: new FormControl<number | null>(null, {
      validators: [Validators.min(0.01), Validators.max(100)],
    }),
    due_on: new FormControl('', { nonNullable: true }),
  });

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
          this.loadTermWeight(e);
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
    if (status === 'published') {
      this.applyStatus(status);
      return;
    }
    this.pendingStatus.set(status);
    this.transitionError.set(null);
    this.transitionConfirmOpen.set(true);
  }

  protected confirmTransition(): void {
    const status = this.pendingStatus();
    if (!status) return;
    this.applyStatus(status, true);
  }

  protected closeTransitionConfirm(): void {
    this.transitionConfirmOpen.set(false);
  }

  private applyStatus(status: EvaluationStatus, fromDialog = false): void {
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
          if (fromDialog) {
            this.transitionConfirmOpen.set(false);
          }
        },
        error: (err) => {
          this.transitionSubmitting.set(false);
          this.transitionError.set(getApiErrorMessage(err, 'No se pudo cambiar el estado.'));
        },
      });
  }

  // ── Edición en borrador y pesos del lapso ────────────────────────────────

  protected openEditDialog(): void {
    const e = this.evaluation();
    if (!e) return;
    this.editError.set(null);
    this.editShowWeight.set(e.weight_percentage !== null);
    this.editForm.reset({
      title: e.title,
      description: e.description ?? '',
      weight_percentage: e.weight_percentage !== null ? Number(e.weight_percentage) : null,
      due_on: e.due_on ?? '',
    });
    this.editOpen.set(true);
  }

  protected closeEditDialog(): void {
    this.editOpen.set(false);
  }

  protected submitEdit(): void {
    const e = this.evaluation();
    if (!e) return;
    if (this.editForm.invalid) {
      this.editForm.markAllAsTouched();
      return;
    }
    const raw = this.editForm.getRawValue();
    const description = raw.description.trim();
    const input: UpdateEvaluationRequest = {
      title: raw.title.trim(),
      description: description ? description : null,
      due_on: raw.due_on || null,
    };
    if (this.editShowWeight() && raw.weight_percentage !== null) {
      input.weight_percentage = raw.weight_percentage;
    }
    this.editSubmitting.set(true);
    this.editError.set(null);
    this.grading
      .updateEvaluation(e.id, input)
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (updated) => {
          this.evaluation.set(updated);
          this.loadTermWeight(updated);
          this.editSubmitting.set(false);
          this.editOpen.set(false);
          this.toast.success('Evaluación actualizada.');
        },
        error: (err) => {
          this.editSubmitting.set(false);
          this.editError.set(getApiErrorMessage(err, 'No se pudo actualizar la evaluación.'));
        },
      });
  }

  /** Pesos acumulados del lapso en Bachillerato (el resto de etapas no pesa). */
  private loadTermWeight(e: EvaluationResponse): void {
    if (e.weight_percentage === null) {
      this.termWeightTotal.set(null);
      return;
    }
    this.grading
      .listEvaluations(e.course_subject_id, { term_id: e.term_id, page: 1, page_size: 100 })
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (page) => {
          const total = page.items
            .filter((item) => item.status !== 'cancelled')
            .reduce((sum, item) => sum + Number(item.weight_percentage ?? 0), 0);
          this.termWeightTotal.set(total);
        },
        error: () => this.termWeightTotal.set(null),
      });
  }

  protected weightLabel(): string {
    const total = this.termWeightTotal();
    return total === null ? '—' : `${total.toFixed(2)}% / 100%`;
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
