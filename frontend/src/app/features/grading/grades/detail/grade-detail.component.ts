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

import { getApiErrorStatus, getApiErrorMessage } from '@core/errors/api-error';
import { SessionService } from '@core/session/session.service';
import { Permission } from '@core/auth/permissions';
import { personDisplayName } from '@core/utils/person-name';
import { GradingService } from '@features/grading/grading.service';
import {
  DescriptiveProgress,
  GradeRequest,
  GradeResponse,
  QualitativeEbra,
} from '@features/grading/grading.types';
import {
  descriptiveProgressTone,
  formatDateTime,
  formatGrade,
  qualitativeGradeLabel,
  qualitativeGradeTone,
  quantitativeGradeTone,
} from '@features/grading/utils/grading-presentation';
import { FormDialogComponent } from '@shared/form-dialog/form-dialog.component';
import { SelectComponent, SelectOption } from '@shared/select/select.component';
import { TextInputComponent } from '@shared/text-input/text-input.component';
import { IconComponent } from '@shared/icon/icon.component';

type GradeMode = 'quantitative' | 'ebra' | 'descriptive';

const QUALITATIVE_OPTIONS: readonly SelectOption[] = [
  { value: 'E', label: 'E — Excelente' },
  { value: 'B', label: 'B — Bien' },
  { value: 'R', label: 'R — Regular' },
  { value: 'A', label: 'A — Aceptable' },
];

const DESCRIPTIVE_OPTIONS: readonly SelectOption[] = [
  { value: 'initiated', label: 'Iniciado' },
  { value: 'in_progress', label: 'En proceso' },
  { value: 'consolidated', label: 'Consolidado' },
];

@Component({
  selector: 'stl-grade-detail',
  imports: [
    RouterLink,
    ReactiveFormsModule,
    FormDialogComponent,
    SelectComponent,
    TextInputComponent,
    IconComponent,
  ],
  templateUrl: './grade-detail.component.html',
  styleUrl: './grade-detail.component.scss',
})
export class GradeDetailComponent {
  protected readonly id = input('');
  protected readonly supersedeFormId = 'supersede-grade-form';
  protected readonly qualitativeOptions = QUALITATIVE_OPTIONS;
  protected readonly descriptiveOptions = DESCRIPTIVE_OPTIONS;

  private readonly grading = inject(GradingService);
  private readonly session = inject(SessionService);
  private readonly router = inject(Router);
  private readonly destroyRef = inject(DestroyRef);

  protected readonly grade = signal<GradeResponse | null>(null);
  protected readonly loading = signal(false);
  protected readonly loadError = signal<string | null>(null);
  protected readonly notFound = signal(false);

  protected readonly canManage = computed(
    () =>
      this.session.hasPermission(Permission.GradeManage) &&
      !this.grade()?.via_homeroom_view,
  );

  protected readonly supersedeOpen = signal(false);
  protected readonly supersedeSubmitting = signal(false);
  protected readonly supersedeError = signal<string | null>(null);
  protected readonly supersedeMode = signal<GradeMode>('quantitative');

  protected readonly voidOpen = signal(false);
  protected readonly voidSubmitting = signal(false);
  protected readonly voidError = signal<string | null>(null);

  protected readonly supersedeForm = new FormGroup({
    quantitative_grade: new FormControl('', { nonNullable: true }),
    qualitative_ebra: new FormControl<QualitativeEbra | ''>('', { nonNullable: true }),
    descriptive_progress: new FormControl<DescriptiveProgress | ''>('', { nonNullable: true }),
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
    this.loadError.set(null);
    this.notFound.set(false);
    this.grading
      .getGrade(id)
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (grade) => {
          this.grade.set(grade);
          this.loading.set(false);
        },
        error: (err) => {
          if (getApiErrorStatus(err) === 404) {
            this.notFound.set(true);
          } else {
            this.loadError.set(getApiErrorMessage(err, 'No se pudo cargar la nota.'));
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


  protected gradeText(g: GradeResponse): string {
    return formatGrade(g.quantitative_grade, g.qualitative_ebra, g.descriptive_progress);
  }

  protected gradeTone(g: GradeResponse): string {
    if (g.quantitative_grade) return quantitativeGradeTone(g.quantitative_grade);
    if (g.qualitative_ebra) return qualitativeGradeTone(g.qualitative_ebra);
    if (g.descriptive_progress) return descriptiveProgressTone(g.descriptive_progress);
    return 'bg-(--color-surface-sunken) text-(--color-text-muted)';
  }

  protected studentLabel(g: GradeResponse): string {
    return personDisplayName(g.student?.first_names, g.student?.last_names);
  }

  protected subjectLabel(g: GradeResponse): string {
    return g.subject_name ?? '—';
  }

  protected courseLabel(g: GradeResponse): string {
    const course = g.course;
    if (!course) return '—';
    const level = course.academic_level_name ?? 'Curso';
    return `${level} · Sección ${course.section}`;
  }

  protected termLabel(g: GradeResponse): string {
    if (!g.term) return '—';
    const name = g.term.name ?? '';
    return name ? `Lapso ${g.term.term_number} · ${name}` : `Lapso ${g.term.term_number}`;
  }

  protected qualitativeLabel(letter: NonNullable<GradeResponse['qualitative_ebra']>): string {
    return qualitativeGradeLabel(letter);
  }

  protected gradedAtLabel(g: GradeResponse): string {
    return formatDateTime(g.graded_at);
  }

  protected voidedAtLabel(g: GradeResponse): string {
    return formatDateTime(g.voided_at);
  }

  // ── Corrección (void + supersede) ─────────────────────────────────────────

  protected openSupersedeDialog(): void {
    this.supersedeError.set(null);
    const regime = this.grade()?.grading_regime;
    this.supersedeMode.set(
      regime === 'qualitative_primary'
        ? 'ebra'
        : regime === 'descriptive'
          ? 'descriptive'
          : 'quantitative',
    );
    this.supersedeForm.reset({
      quantitative_grade: this.grade()?.quantitative_grade ?? '',
      qualitative_ebra: this.grade()?.qualitative_ebra ?? '',
      descriptive_progress: this.grade()?.descriptive_progress ?? '',
      observation: this.grade()?.observation ?? '',
      reason: '',
    });
    this.supersedeOpen.set(true);
  }

  protected closeSupersedeDialog(): void {
    this.supersedeOpen.set(false);
  }

  protected submitSupersede(): void {
    const g = this.grade();
    if (!g) return;
    // Solo el motivo es obligatorio para todos los regímenes; el valor se
    // valida según el control activo más abajo.
    if (this.supersedeForm.controls.reason.invalid) {
      this.supersedeForm.controls.reason.markAsTouched();
      return;
    }
    const raw = this.supersedeForm.getRawValue();
    const mode = this.supersedeMode();
    const request: GradeRequest = {};
    if (mode === 'quantitative') {
      const n = Number(raw.quantitative_grade);
      if (Number.isNaN(n) || n < 1 || n > 20) {
        this.supersedeError.set('La nota numérica debe estar entre 1.00 y 20.00.');
        return;
      }
      request.quantitative_grade = n;
    } else if (mode === 'ebra') {
      if (!raw.qualitative_ebra) {
        this.supersedeError.set('Selecciona una letra EBRA.');
        return;
      }
      request.qualitative_ebra = raw.qualitative_ebra;
    } else {
      if (!raw.descriptive_progress) {
        this.supersedeError.set('Selecciona un progreso descriptivo.');
        return;
      }
      request.descriptive_progress = raw.descriptive_progress;
    }
    if (raw.observation.trim()) {
      request.observation = raw.observation.trim();
    }
    const reason = raw.reason.trim();
    if (reason) {
      request.reason = reason;
    }

    this.supersedeSubmitting.set(true);
    this.supersedeError.set(null);
    this.grading
      .upsertGrade(g.evaluation_id, g.enrollment_id, request)
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (updated) => {
          this.grade.set(updated);
          this.supersedeSubmitting.set(false);
          this.supersedeOpen.set(false);
        },
        error: (err) => {
          this.supersedeSubmitting.set(false);
          this.supersedeError.set(getApiErrorMessage(err, 'No se pudo registrar la corrección.'));
        },
      });
  }

  // ── Anulación ─────────────────────────────────────────────────────────────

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
      .voidGrade(g.evaluation_id, g.enrollment_id, { void_reason: reason })
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: () => {
          this.voidSubmitting.set(false);
          this.voidOpen.set(false);
          this.router.navigate(['/grading/grades']);
        },
        error: (err) => {
          this.voidSubmitting.set(false);
          this.voidError.set(getApiErrorMessage(err, 'No se pudo anular la nota.'));
        },
      });
  }
}
