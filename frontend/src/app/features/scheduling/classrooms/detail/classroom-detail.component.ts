import { Component, computed, DestroyRef, effect, inject, input, signal } from '@angular/core';
import { Router, RouterLink } from '@angular/router';
import {
  FormControl,
  FormGroup,
  ReactiveFormsModule,
  Validators,
} from '@angular/forms';
import { takeUntilDestroyed } from '@angular/core/rxjs-interop';

import { getApiErrorStatus, getApiErrorCode, getApiErrorMessage } from '@core/errors/api-error';
import { Permission } from '@core/auth/permissions';
import { SessionService } from '@core/session/session.service';
import { SchedulingService } from '@features/scheduling/scheduling.service';
import {
  ClassroomResponse,
  scheduleOverlapCopy,
  UpdateClassroomInput,
} from '@features/scheduling/scheduling.types';
import { formatDateTime } from '@features/scheduling/utils/scheduling-presentation';
import { TextInputComponent } from '@shared/text-input/text-input.component';
import { FormDialogComponent } from '@shared/form-dialog/form-dialog.component';
import { ConfirmDialogComponent } from '@shared/confirm-dialog/confirm-dialog.component';
import { ToastService } from '@shared/toast/toast.service';
import { IconComponent } from '@shared/icon/icon.component';

@Component({
  selector: 'stl-classroom-detail',
  imports: [
    RouterLink,
    ReactiveFormsModule,
    TextInputComponent,
    FormDialogComponent,
    ConfirmDialogComponent,
    IconComponent,
  ],
  templateUrl: './classroom-detail.component.html',
  styleUrl: './classroom-detail.component.scss',
})
export class ClassroomDetailComponent {
  protected readonly id = input('');

  private readonly scheduling = inject(SchedulingService);
  private readonly router = inject(Router);
  private readonly destroyRef = inject(DestroyRef);
  private readonly session = inject(SessionService);

  protected readonly canManage = computed(() => this.session.can(Permission.ClassroomManage));
  private readonly toast = inject(ToastService);

  protected readonly classroom = signal<ClassroomResponse | null>(null);
  protected readonly loading = signal(false);
  protected readonly loadError = signal<string | null>(null);
  protected readonly notFound = signal(false);

  // ── Estado del modal editar ─────────────────────────────

  protected readonly editOpen = signal(false);
  protected readonly editSubmitting = signal(false);
  protected readonly editError = signal<string | null>(null);
  protected readonly editFormId = 'edit-classroom-form';

  protected readonly editForm = new FormGroup({
    code: new FormControl('', { nonNullable: true, validators: [Validators.required, Validators.maxLength(30)] }),
    name: new FormControl('', { nonNullable: true }),
    capacity: new FormControl<number | null>(null),
  });

  // ── Estado del confirm delete ──────────────────────────

  protected readonly deleteOpen = signal(false);
  protected readonly deleteSubmitting = signal(false);
  protected readonly deleteError = signal<string | null>(null);

  constructor() {
    effect(() => {
      const id = this.id();
      if (id && this.classroom()?.id !== id) {
        this.load(id);
      }
    });
  }

  protected capacityLabel(): string {
    const c = this.classroom();
    return c ? `${c.capacity} puestos` : '—';
  }

  protected createdAtLabel(): string {
    const c = this.classroom();
    return c ? formatDateTime(c.created_at) : '—';
  }

  protected updatedAtLabel(): string {
    const c = this.classroom();
    return c ? formatDateTime(c.updated_at) : '—';
  }

  // ── Editar ────────────────────────────────────────────

  protected openEditDialog(): void {
    const c = this.classroom();
    if (!c) return;
    this.editError.set(null);
    this.editForm.reset({
      code: c.code,
      name: c.name ?? '',
      capacity: c.capacity,
    });
    this.editOpen.set(true);
  }

  protected closeEditDialog(): void {
    this.editOpen.set(false);
  }

  protected submitEdit(): void {
    const c = this.classroom();
    if (!c || this.editForm.invalid) {
      this.editForm.markAllAsTouched();
      return;
    }
    this.editSubmitting.set(true);
    this.editError.set(null);
    const raw = this.editForm.getRawValue();
    const input: UpdateClassroomInput = {
      code: raw.code.trim(),
      name: raw.name.trim() || null,
      capacity: raw.capacity ?? undefined,
    };
    this.scheduling
      .updateClassroom(c.id, input)
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (updated) => {
          this.classroom.set(updated);
          this.editSubmitting.set(false);
          this.editOpen.set(false);
        },
        error: (err) => {
          this.editSubmitting.set(false);
          const code = getApiErrorCode(err);
          this.editError.set(
            code ? scheduleOverlapCopy(code) : 'No se pudo actualizar el aula.',
          );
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
    const c = this.classroom();
    if (!c) return;
    this.deleteSubmitting.set(true);
    this.deleteError.set(null);
    this.scheduling
      .deleteClassroom(c.id)
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: () => {
          this.deleteSubmitting.set(false);
          this.deleteOpen.set(false);
          this.toast.success('Aula eliminada.');
          this.router.navigate(['/scheduling/classrooms']);
        },
        error: (err) => {
          this.deleteSubmitting.set(false);
          this.deleteError.set(getApiErrorMessage(err, 'No se pudo eliminar el aula.'));
        },
      });
  }

  private load(id: string): void {
    this.loading.set(true);
    this.loadError.set(null);
    this.notFound.set(false);
    this.scheduling
      .getClassroom(id)
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (c) => {
          this.classroom.set(c);
          this.loading.set(false);
        },
        error: (err) => {
          if (getApiErrorStatus(err) === 404) {
            this.notFound.set(true);
          } else {
            this.loadError.set(getApiErrorMessage(err, 'No se pudo cargar el aula.'));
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
