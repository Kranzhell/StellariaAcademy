import { Component, DestroyRef, effect, inject, input, signal } from '@angular/core';
import { Router, RouterLink } from '@angular/router';
import {
  FormControl,
  FormGroup,
  ReactiveFormsModule,
  Validators,
} from '@angular/forms';
import { takeUntilDestroyed } from '@angular/core/rxjs-interop';

import { EnrollmentService } from '@features/enrollment/enrollment.service';
import {
  GradingScale,
  SubjectResponse,
  UpdateSubjectInput,
} from '@features/enrollment/enrollment.types';
import {
  formatDateTime,
  gradingScaleLabel,
  isQuantitativeScale,
} from '@features/enrollment/utils/enrollment-presentation';
import { SelectComponent, SelectOption } from '@shared/select/select.component';
import { TextInputComponent } from '@shared/text-input/text-input.component';
import { FormDialogComponent } from '@shared/form-dialog/form-dialog.component';
import { ConfirmDialogComponent } from '@shared/confirm-dialog/confirm-dialog.component';

const GRADING_SCALE_OPTIONS: ReadonlyArray<SelectOption> = [
  { value: 'quantitative_1_20', label: 'Cuantitativa 1–20' },
  { value: 'qualitative_letters_a_e', label: 'Cualitativa A–E' },
  { value: 'qualitative_descriptive_ebra', label: 'Cualitativa E/B/R/A' },
];

@Component({
  selector: 'stl-subject-detail',
  imports: [
    RouterLink,
    ReactiveFormsModule,
    TextInputComponent,
    SelectComponent,
    FormDialogComponent,
    ConfirmDialogComponent,
  ],
  templateUrl: './subject-detail.component.html',
  styleUrl: './subject-detail.component.scss',
})
export class SubjectDetailComponent {
  protected readonly id = input('');

  private readonly enrollment = inject(EnrollmentService);
  private readonly router = inject(Router);
  private readonly destroyRef = inject(DestroyRef);

  protected readonly subject = signal<SubjectResponse | null>(null);
  protected readonly loading = signal(false);
  protected readonly notFound = signal(false);

  // ── Estado del modal de edición ─────────────────────────────

  protected readonly editOpen = signal(false);
  protected readonly editSubmitting = signal(false);
  protected readonly editError = signal<string | null>(null);
  protected readonly editFormId = 'edit-subject-form';
  protected readonly gradingScaleOptions = GRADING_SCALE_OPTIONS;

  protected readonly editForm = new FormGroup({
    name: new FormControl('', { nonNullable: true, validators: [Validators.required] }),
    code: new FormControl('', { nonNullable: true }),
    default_grading_scale: new FormControl<GradingScale>('quantitative_1_20', { nonNullable: true }),
    report_card_order: new FormControl<number | null>(null),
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

  protected scaleLabel(s: SubjectResponse): string {
    return gradingScaleLabel(s.default_grading_scale);
  }

  protected scaleKind(s: SubjectResponse): string {
    return isQuantitativeScale(s.default_grading_scale)
      ? 'Cuantitativa'
      : 'Cualitativa';
  }

  protected createdAtLabel(s: SubjectResponse): string {
    return formatDateTime(s.created_at);
  }

  protected updatedAtLabel(s: SubjectResponse): string {
    return formatDateTime(s.updated_at);
  }

  // ── Editar ──────────────────────────────────────────────

  protected openEditDialog(): void {
    const s = this.subject();
    if (!s) return;
    this.editError.set(null);
    this.editForm.reset({
      name: s.name,
      code: s.code ?? '',
      default_grading_scale: s.default_grading_scale as GradingScale,
      report_card_order: s.report_card_order,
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
    this.editSubmitting.set(true);
    this.editError.set(null);
    const raw = this.editForm.getRawValue();
    const input: UpdateSubjectInput = {
      name: raw.name.trim(),
      code: raw.code.trim() || null,
      default_grading_scale: raw.default_grading_scale,
      report_card_order: raw.report_card_order ?? undefined,
    };
    this.enrollment
      .updateSubject(s.id, input)
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (updated) => {
          this.subject.set(updated);
          this.editSubmitting.set(false);
          this.editOpen.set(false);
        },
        error: () => {
          this.editSubmitting.set(false);
          this.editError.set('No se pudo actualizar la materia.');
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
          this.router.navigate(['/enrollment/subjects']);
        },
        error: () => {
          this.deleteSubmitting.set(false);
          this.deleteError.set('No se pudo eliminar la materia.');
        },
      });
  }

  private load(id: string): void {
    this.loading.set(true);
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
          if (err?.status === 404) {
            this.notFound.set(true);
          }
          this.loading.set(false);
        },
      });
  }
}
