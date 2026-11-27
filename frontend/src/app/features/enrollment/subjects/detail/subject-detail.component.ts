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
import { SubjectResponse, UpdateSubjectInput } from '@features/enrollment/enrollment.types';
import {
  draftFromSubject,
  subjectStageLabel,
} from '@features/enrollment/utils/subject-stages';
import { TextInputComponent } from '@shared/text-input/text-input.component';
import { FormDialogComponent } from '@shared/form-dialog/form-dialog.component';
import { ConfirmDialogComponent } from '@shared/confirm-dialog/confirm-dialog.component';
import { ToastService } from '@shared/toast/toast.service';
import { IconComponent } from '@shared/icon/icon.component';
import { trimmedRequired } from '@core/validators/form.validators';

@Component({
  selector: 'stl-subject-detail',
  imports: [
    RouterLink,
    ReactiveFormsModule,
    TextInputComponent,
    FormDialogComponent,
    ConfirmDialogComponent,
    IconComponent,
  ],
  templateUrl: './subject-detail.component.html',
  styleUrl: './subject-detail.component.scss',
})
export class SubjectDetailComponent {
  protected readonly id = input('');

  private readonly enrollment = inject(EnrollmentService);
  private readonly router = inject(Router);
  private readonly destroyRef = inject(DestroyRef);
  private readonly session = inject(SessionService);

  protected readonly canManage = computed(() => this.session.can(Permission.SubjectManage));
  private readonly toast = inject(ToastService);

  protected readonly subject = signal<SubjectResponse | null>(null);
  protected readonly loading = signal(false);
  protected readonly loadError = signal<string | null>(null);
  protected readonly notFound = signal(false);

  // ── Estado del modal de edición ─────────────────────────────

  protected readonly editOpen = signal(false);
  protected readonly editSubmitting = signal(false);
  protected readonly editError = signal<string | null>(null);
  protected readonly editFormId = 'edit-subject-form';

  protected readonly editForm = new FormGroup({
    name: new FormControl('', { nonNullable: true, validators: [Validators.required, trimmedRequired] }),
    is_specialty: new FormControl(false, { nonNullable: true }),
    report_card_order: new FormControl<number | null>(null),
    scope: new FormGroup({
      applies_to_preschool: new FormControl(false, { nonNullable: true }),
      applies_to_primary: new FormControl(true, { nonNullable: true }),
    }),
  });

  // ── Estado del confirm de borrado ──────────────────────────

  protected readonly deleteOpen = signal(false);
  protected readonly deleteSubmitting = signal(false);
  protected readonly deleteError = signal<string | null>(null);
  protected readonly deleteTone: 'danger' | 'neutral' = 'danger';

  constructor() {
    effect(() => {
      const id = this.id();
      if (id && this.subject()?.id !== id) {
        this.load(id);
      }
    });
  }

  protected specialtyLabel(s: SubjectResponse): string {
    return s.is_specialty ? 'Especialidad' : 'Materia regular';
  }

  protected scopeLabel(s: SubjectResponse): string {
    return subjectStageLabel(s);
  }

  // ── Editar ──────────────────────────────────────────────

  protected openEditDialog(): void {
    const s = this.subject();
    if (!s) return;
    this.editError.set(null);
    this.editForm.reset({
      name: s.name,
      is_specialty: s.is_specialty,
      report_card_order: s.report_card_order,
      scope: draftFromSubject(s),
    });
    this.editOpen.set(true);
  }

  protected closeEditDialog(): void {
    this.editOpen.set(false);
  }

  protected submitEdit(): void {
    const s = this.subject();
    if (!s || this.editForm.invalid) {
      this.editForm.markAllAsTouched();
      return;
    }
    const raw = this.editForm.getRawValue();
    this.editSubmitting.set(true);
    this.editError.set(null);
    const input: UpdateSubjectInput = {
      name: raw.name.trim(),
      is_specialty: raw.is_specialty,
      report_card_order: raw.report_card_order ?? undefined,
    };
    // Sin etapas marcadas se conserva el alcance actual (incluidas materias
    // legacy sin etapa); con etapas, el backend actualiza las columnas.
    if (raw.scope.applies_to_preschool || raw.scope.applies_to_primary) {
      input.applies_to_preschool = raw.scope.applies_to_preschool;
      input.applies_to_primary = raw.scope.applies_to_primary;
    }
    this.enrollment
      .updateSubject(s.id, input)
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (updated) => {
          this.subject.set(updated);
          this.editSubmitting.set(false);
          this.editOpen.set(false);
        },
        error: (err) => {
          this.editSubmitting.set(false);
          this.editError.set(getApiErrorMessage(err, 'No se pudo actualizar la materia.'));
        },
      });
  }

  // ── Borrar ──────────────────────────────────────────────

  protected openDeleteDialog(): void {
    this.deleteError.set(null);
    this.deleteOpen.set(true);
  }

  protected closeDeleteDialog(): void {
    this.deleteOpen.set(false);
  }

  protected confirmDelete(): void {
    const s = this.subject();
    if (!s) return;
    this.deleteSubmitting.set(true);
    this.deleteError.set(null);
    this.enrollment
      .deleteSubject(s.id)
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: () => {
          this.deleteSubmitting.set(false);
          this.deleteOpen.set(false);
          this.toast.success('Materia eliminada.');
          this.router.navigate(['/enrollment/subjects']);
        },
        error: (err) => {
          this.deleteSubmitting.set(false);
          this.deleteError.set(getApiErrorMessage(err, 'No se pudo eliminar la materia.'));
        },
      });
  }

  private load(id: string): void {
    this.loading.set(true);
    this.loadError.set(null);
    this.notFound.set(false);
    this.enrollment
      .getSubject(id)
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (s) => {
          this.subject.set(s);
          this.loading.set(false);
        },
        error: (err) => {
          if (getApiErrorStatus(err) === 404) {
            this.notFound.set(true);
          } else {
            this.loadError.set(getApiErrorMessage(err, 'No se pudo cargar la materia.'));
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
