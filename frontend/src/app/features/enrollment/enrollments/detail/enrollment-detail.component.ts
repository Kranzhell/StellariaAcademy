import { Component, computed, DestroyRef, effect, inject, input, signal } from '@angular/core';
import { Router, RouterLink } from '@angular/router';
import {
  FormControl,
  FormGroup,
  ReactiveFormsModule,
  Validators,
} from '@angular/forms';
import { takeUntilDestroyed } from '@angular/core/rxjs-interop';

import { getApiErrorStatus, getApiErrorMessage } from '@core/errors/api-error';
import { Permission } from '@core/auth/permissions';
import { SessionService } from '@core/session/session.service';
import { EnrollmentService } from '@features/enrollment/enrollment.service';
import {
  EnrollmentResponse,
  EnrollmentStatus,
  UpdateEnrollmentStatusInput,
} from '@features/enrollment/enrollment.types';
import {
  enrollmentStatusLabel,
  enrollmentStatusTone,
  formatDate,
} from '@features/enrollment/utils/enrollment-presentation';
import { DateInputComponent } from '@shared/date-input/date-input.component';
import { SelectComponent, SelectOption } from '@shared/select/select.component';
import { FormDialogComponent } from '@shared/form-dialog/form-dialog.component';
import { ConfirmDialogComponent } from '@shared/confirm-dialog/confirm-dialog.component';
import { ToastService } from '@shared/toast/toast.service';

const STATUS_OPTIONS: ReadonlyArray<SelectOption> = [
  { value: 'active', label: 'Activa' },
  { value: 'repeating', label: 'Repite' },
  { value: 'withdrawn', label: 'Retirada' },
  { value: 'transferred', label: 'Trasladada' },
  { value: 'promoted', label: 'Promovida' },
  { value: 'graduated', label: 'Graduada' },
  { value: 'cancelled', label: 'Cancelada' },
];

@Component({
  selector: 'stl-enrollment-detail',
  imports: [
    RouterLink,
    ReactiveFormsModule,
    SelectComponent,
    DateInputComponent,
    FormDialogComponent,
    ConfirmDialogComponent,
  ],
  templateUrl: './enrollment-detail.component.html',
  styleUrl: './enrollment-detail.component.scss',
})
export class EnrollmentDetailComponent {
  protected readonly id = input('');

  private readonly enrollment = inject(EnrollmentService);
  private readonly router = inject(Router);
  private readonly destroyRef = inject(DestroyRef);
  private readonly session = inject(SessionService);

  protected readonly canManage = computed(() => this.session.can(Permission.EnrollmentManage));
  private readonly toast = inject(ToastService);

  protected readonly enrollmentData = signal<EnrollmentResponse | null>(null);
  protected readonly loading = signal(false);
  protected readonly loadError = signal<string | null>(null);
  protected readonly notFound = signal(false);

  // ── Estado del modal editar status (state machine) ─────────

  protected readonly editOpen = signal(false);
  protected readonly editSubmitting = signal(false);
  protected readonly editError = signal<string | null>(null);
  protected readonly editFormId = 'edit-enrollment-form';
  protected readonly statusOptions = STATUS_OPTIONS;

  protected readonly editForm = new FormGroup({
    status: new FormControl<EnrollmentStatus>('active', { nonNullable: true, validators: [Validators.required] }),
    withdrawal_date: new FormControl('', { nonNullable: true }),
  });

  // ── Estado del confirm delete ──────────────────────────

  protected readonly deleteOpen = signal(false);
  protected readonly deleteSubmitting = signal(false);
  protected readonly deleteError = signal<string | null>(null);

  constructor() {
    effect(() => {
      const id = this.id();
      if (id && this.enrollmentData()?.id !== id) {
        this.load(id);
      }
    });
  }

  protected statusLabel(): string {
    const e = this.enrollmentData();
    return e ? enrollmentStatusLabel(e.status) : '';
  }

  protected statusTone(): string {
    const e = this.enrollmentData();
    return e ? enrollmentStatusTone(e.status) : '';
  }

  protected enrollmentDateLabel(): string {
    const e = this.enrollmentData();
    return e ? formatDate(e.enrollment_date) : '—';
  }

  protected withdrawalDateLabel(): string {
    return formatDate(this.enrollmentData()?.withdrawal_date ?? null);
  }

  protected studentCode(): string {
    return this.enrollmentData()?.student?.student_code ?? '—';
  }

  protected sectionLabel(): string {
    return this.enrollmentData()?.course?.section ?? '—';
  }

  // ── Editar (PATCH status, máquina de estados) ───────────

  protected openEditDialog(): void {
    const e = this.enrollmentData();
    if (!e) return;
    this.editError.set(null);
    this.editForm.reset({
      status: e.status as EnrollmentStatus,
      withdrawal_date: e.withdrawal_date ?? '',
    });
    this.editOpen.set(true);
  }

  protected closeEditDialog(): void {
    this.editOpen.set(false);
  }

  protected submitEdit(): void {
    const e = this.enrollmentData();
    if (!e || this.editForm.invalid) {
      this.editForm.markAllAsTouched();
      return;
    }
    this.editSubmitting.set(true);
    this.editError.set(null);
    const raw = this.editForm.getRawValue();
    const input: UpdateEnrollmentStatusInput = {
      status: raw.status,
      withdrawal_date: raw.withdrawal_date || undefined,
    };
    this.enrollment
      .updateEnrollmentStatus(e.id, input)
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (updated) => {
          this.enrollmentData.set(updated);
          this.editSubmitting.set(false);
          this.editOpen.set(false);
        },
        error: (err) => {
          this.editSubmitting.set(false);
          this.editError.set(getApiErrorMessage(err, 'No se pudo actualizar el estado de la matrícula.'));
        },
      });
  }

  // ── Eliminar ──────────────────────────────────────────

  protected openDeleteDialog(): void {
    this.deleteOpen.set(true);
  }

  protected closeDeleteDialog(): void {
    this.deleteOpen.set(false);
  }

  protected confirmDelete(): void {
    const e = this.enrollmentData();
    if (!e) return;
    this.deleteSubmitting.set(true);
    this.deleteError.set(null);
    this.enrollment
      .deleteEnrollment(e.id)
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: () => {
          this.deleteSubmitting.set(false);
          this.deleteOpen.set(false);
          this.toast.success('Matrícula eliminada.');
          this.router.navigate(['/enrollment/enrollments']);
        },
        error: (err) => {
          this.deleteSubmitting.set(false);
          this.deleteError.set(getApiErrorMessage(err, 'No se pudo eliminar la matrícula.'));
        },
      });
  }

  private load(id: string): void {
    this.loading.set(true);
    this.loadError.set(null);
    this.notFound.set(false);
    this.enrollment
      .getEnrollment(id)
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (e) => {
          this.enrollmentData.set(e);
          this.loading.set(false);
        },
        error: (err) => {
          if (getApiErrorStatus(err) === 404) {
            this.notFound.set(true);
          } else {
            this.loadError.set(getApiErrorMessage(err, 'No se pudo cargar la matrícula.'));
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

}
