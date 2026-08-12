import {
  Component,
  DestroyRef,
  computed,
  effect,
  inject,
  input,
  signal,
} from '@angular/core';
import { Router, RouterLink } from '@angular/router';
import { FormControl, FormGroup, ReactiveFormsModule, Validators } from '@angular/forms';
import { takeUntilDestroyed } from '@angular/core/rxjs-interop';

import { SessionService } from '@core/session/session.service';
import { Permission } from '@core/auth/permissions';
import { GradingService } from '@features/grading/grading.service';
import {
  GradeResponse,
  QualitativeGrade,
  SupersedeGradeRequest,
} from '@features/grading/grading.types';
import {
  formatDateTime,
  formatGrade,
  qualitativeGradeLabel,
  qualitativeGradeTone,
  quantitativeGradeTone,
} from '@features/grading/utils/grading-presentation';
import { FormDialogComponent } from '@shared/form-dialog/form-dialog.component';
import { SelectComponent, SelectOption } from '@shared/select/select.component';
import { TextInputComponent } from '@shared/text-input/text-input.component';

const QUALITATIVE_OPTIONS: readonly SelectOption[] = [
  { value: 'E', label: 'E — Excelente' },
  { value: 'B', label: 'B — Bueno' },
  { value: 'R', label: 'R — Regular' },
  { value: 'A', label: 'A — Aprobado' },
  { value: 'C', label: 'C — Condicionado' },
  { value: 'D', label: 'D — Deficiente' },
];

@Component({
  selector: 'stl-grade-detail',
  imports: [
    RouterLink,
    ReactiveFormsModule,
    FormDialogComponent,
    SelectComponent,
    TextInputComponent,
  ],
  templateUrl: './grade-detail.component.html',
  styleUrl: './grade-detail.component.scss',
})
export class GradeDetailComponent {
  protected readonly id = input('');
  protected readonly supersedeFormId = 'supersede-grade-form';
  protected readonly qualitativeOptions = QUALITATIVE_OPTIONS;

  private readonly grading = inject(GradingService);
  private readonly session = inject(SessionService);
  private readonly router = inject(Router);
  private readonly destroyRef = inject(DestroyRef);

  protected readonly grade = signal<GradeResponse | null>(null);
  protected readonly loading = signal(false);
  protected readonly notFound = signal(false);

  protected readonly canManage = computed(() => this.session.hasPermission(Permission.GradeManage));

  protected readonly supersedeOpen = signal(false);
  protected readonly supersedeSubmitting = signal(false);
  protected readonly supersedeError = signal<string | null>(null);

  protected readonly voidOpen = signal(false);
  protected readonly voidSubmitting = signal(false);
  protected readonly voidError = signal<string | null>(null);

  protected readonly supersedeForm = new FormGroup({
    mode: new FormControl<'quantitative' | 'qualitative'>('quantitative', { nonNullable: true }),
    quantitative_grade: new FormControl('', { nonNullable: true }),
    qualitative_grade: new FormControl<QualitativeGrade | ''>('', { nonNullable: true }),
    observation: new FormControl('', { nonNullable: true }),
    reason: new FormControl('', { nonNullable: true, validators: [Validators.required] }),
  });

  constructor() {
    effect(() => {
      const id = this.id();
      if (id && this.grade()?.id !== id) {
        this.load(id);
      }
    });
  }

  protected load(id: string): void {
    this.loading.set(true);
    this.notFound.set(false);
    this.grading
      .getGrade(id)
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (g) => {
          this.grade.set(g);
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

  protected gradeText(g: GradeResponse): string {
    return formatGrade(g.quantitative_grade, g.qualitative_grade);
  }

  protected gradeTone(g: GradeResponse): string {
    if (g.quantitative_grade) return quantitativeGradeTone(g.quantitative_grade);
    if (g.qualitative_grade) return qualitativeGradeTone(g.qualitative_grade);
    return 'bg-(--color-surface-sunken) text-(--color-text-muted)';
  }

  protected qualitativeLabel(letter: NonNullable<GradeResponse['qualitative_grade']>): string {
    return qualitativeGradeLabel(letter);
  }

  protected gradedAtLabel(g: GradeResponse): string {
    return formatDateTime(g.graded_at);
  }

  protected voidedAtLabel(g: GradeResponse): string {
    return formatDateTime(g.voided_at);
  }

  // ── Supersede ─────────────────────────────────────────────────────────────

  protected openSupersedeDialog(): void {
    this.supersedeError.set(null);
    this.supersedeForm.reset({
      mode: 'quantitative',
      quantitative_grade: this.grade()?.quantitative_grade ?? '',
      qualitative_grade: this.grade()?.qualitative_grade ?? '',
      observation: this.grade()?.observation ?? '',
      reason: '',
    });
    this.supersedeOpen.set(true);
  }

  protected closeSupersedeDialog(): void {
    this.supersedeOpen.set(false);
  }

  protected setMode(mode: 'quantitative' | 'qualitative'): void {
    this.supersedeForm.controls.mode.setValue(mode);
  }

  protected submitSupersede(): void {
    const g = this.grade();
    if (!g) return;
    if (this.supersedeForm.invalid) {
      this.supersedeForm.markAllAsTouched();
      return;
    }
    const raw = this.supersedeForm.getRawValue();
    const request: SupersedeGradeRequest = { reason: raw.reason.trim() };
    if (raw.mode === 'quantitative') {
      const n = Number(raw.quantitative_grade);
      if (Number.isNaN(n) || n < 0 || n > 20) {
        this.supersedeError.set('La nota cuantitativa debe estar entre 0 y 20.');
        return;
      }
      request.quantitative_grade = n;
    } else {
      if (!raw.qualitative_grade) {
        this.supersedeError.set('Selecciona una letra cualitativa.');
        return;
      }
      request.qualitative_grade = raw.qualitative_grade;
    }
    if (raw.observation.trim()) {
      request.observation = raw.observation.trim();
    }

    this.supersedeSubmitting.set(true);
    this.supersedeError.set(null);
    this.grading
      .supersedeGrade(g.id, request)
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (updated) => {
          this.grade.set(updated);
          this.supersedeSubmitting.set(false);
          this.supersedeOpen.set(false);
        },
        error: (err) => {
          this.supersedeSubmitting.set(false);
          this.supersedeError.set(
            err?.error?.message ?? 'No se pudo registrar la corrección.',
          );
        },
      });
  }

  // ── Void ───────────────────────────────────────────────────────────────────

  protected readonly voidFormId = 'void-grade-form';
  protected readonly voidForm = new FormGroup({
    reason: new FormControl('', { nonNullable: true, validators: [Validators.required] }),
  });

  protected openVoidDialog(): void {
    this.voidError.set(null);
    this.voidForm.reset({ reason: '' });
    this.voidOpen.set(true);
  }

  protected closeVoidDialog(): void {
    this.voidOpen.set(false);
  }

  protected submitVoid(): void {
    const g = this.grade();
    if (!g) return;
    if (this.voidForm.invalid) {
      this.voidForm.markAllAsTouched();
      return;
    }
    this.voidSubmitting.set(true);
    this.voidError.set(null);
    const reason = this.voidForm.controls.reason.value.trim();
    this.grading
      .voidGrade(g.id, { reason })
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: () => {
          this.voidSubmitting.set(false);
          this.voidOpen.set(false);
          this.router.navigate(['/grading/grades']);
        },
        error: (err) => {
          this.voidSubmitting.set(false);
          this.voidError.set(err?.error?.message ?? 'No se pudo anular la nota.');
        },
      });
  }
}
