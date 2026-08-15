import { Component, DestroyRef, computed, inject, signal } from '@angular/core';
import { RouterLink } from '@angular/router';
import {
  FormControl,
  FormGroup,
  ReactiveFormsModule,
  Validators,
} from '@angular/forms';
import { takeUntilDestroyed } from '@angular/core/rxjs-interop';

import { AcademicCalendarService } from '@features/academic-calendar/academic-calendar.service';
import {
  AcademicTermResponse,
  SchoolYearResponse,
} from '@features/academic-calendar/academic-calendar.types';
import { EnrollmentService } from '@features/enrollment/enrollment.service';
import {
  CourseResponse,
  CourseSubjectResponse,
  EnrollmentResponse,
  Page,
} from '@features/enrollment/enrollment.types';
import { GradingService } from '@features/grading/grading.service';
import {
  CreateTermResultRequest,
  QualitativeGrade,
  TermResultResponse,
} from '@features/grading/grading.types';
import {
  formatDateTime,
  formatGrade,
  qualitativeGradeTone,
  quantitativeGradeTone,
} from '@features/grading/utils/grading-presentation';
import { SelectComponent, SelectOption } from '@shared/select/select.component';
import { TextInputComponent } from '@shared/text-input/text-input.component';
import { WizardFormDialogComponent } from '@shared/wizard-form-dialog/wizard-form-dialog.component';
import { WizardStep } from '@shared/wizard-steps/wizard-steps.component';

const QUALITATIVE_GRADE_OPTIONS: ReadonlyArray<SelectOption> = [
  { value: 'E', label: 'E — Excelente' },
  { value: 'B', label: 'B — Bueno' },
  { value: 'R', label: 'R — Regular' },
  { value: 'A', label: 'A — Aprobado' },
  { value: 'C', label: 'C — Condicionado' },
  { value: 'D', label: 'D — Deficiente' },
];

const STEPS: ReadonlyArray<WizardStep> = [
  { id: 'when', label: 'Año, lapso y curso' },
  { id: 'what', label: 'Materia, estudiante y nota final' },
];

const FIELDS_BY_STEP: ReadonlyArray<ReadonlyArray<string>> = [
  ['school_year_id', 'course_id'],
  ['course_subject_id', 'enrollment_id'],
];

@Component({
  selector: 'stl-term-results-list',
  imports: [
    RouterLink,
    ReactiveFormsModule,
    TextInputComponent,
    SelectComponent,
    WizardFormDialogComponent,
  ],
  templateUrl: './term-results-list.component.html',
  styleUrl: './term-results-list.component.scss',
})
export class TermResultsListComponent {
  private readonly grading = inject(GradingService);
  private readonly academicCalendar = inject(AcademicCalendarService);
  private readonly enrollment = inject(EnrollmentService);
  private readonly destroyRef = inject(DestroyRef);

  protected readonly items = signal<TermResultResponse[]>([]);
  protected readonly nextCursor = signal<string | null>(null);
  protected readonly loading = signal(false);
  protected readonly searchTerm = signal('');

  protected readonly hasMore = computed(() => this.nextCursor() !== null);
  protected readonly isEmpty = computed(() => this.items().length === 0 && !this.loading());
  protected readonly hasNoMatches = computed(
    () => this.searchTerm().trim().length > 0 && this.filtered().length === 0,
  );

  protected readonly filtered = computed(() => {
    const term = this.searchTerm().trim().toLowerCase();
    if (!term) {
      return this.items();
    }
    return this.items().filter((r) => {
      const name = r.term?.name ?? '';
      const number = r.term?.term_number != null ? String(r.term.term_number) : '';
      return `${name} ${number}`.toLowerCase().includes(term);
    });
  });

  // ── Estado del modal crear (wizard 2 pasos) ────────────

  protected readonly createOpen = signal(false);
  protected readonly createSubmitting = signal(false);
  protected readonly createError = signal<string | null>(null);
  protected readonly createFormId = 'create-term-result-form';
  protected readonly currentStep = signal(0);
  protected readonly steps = STEPS;
  protected readonly qualitativeOptions = QUALITATIVE_GRADE_OPTIONS;

  protected readonly schoolYearOptions = signal<SelectOption[]>([]);
  protected readonly termOptions = signal<SelectOption[]>([]);
  protected readonly courseOptions = signal<SelectOption[]>([]);
  protected readonly courseSubjectOptions = signal<SelectOption[]>([]);
  protected readonly enrollmentOptions = signal<SelectOption[]>([]);

  protected readonly createForm = new FormGroup({
    school_year_id: new FormControl('', { nonNullable: true, validators: [Validators.required] }),
    term_id: new FormControl('', { nonNullable: true, validators: [Validators.required] }),
    course_id: new FormControl('', { nonNullable: true, validators: [Validators.required] }),
    course_subject_id: new FormControl('', { nonNullable: true, validators: [Validators.required] }),
    enrollment_id: new FormControl('', { nonNullable: true, validators: [Validators.required] }),
    quantitative_final: new FormControl<number | null>(null, { validators: [Validators.min(0), Validators.max(20)] }),
    qualitative_final: new FormControl<string>(''),
  });

  constructor() {
    this.loadPage(null);

    this.createForm.controls.school_year_id.valueChanges
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe((syId) => {
        this.createForm.controls.term_id.setValue('', { emitEvent: false });
        this.termOptions.set([]);
        if (syId) this.loadTermsForYear(syId);
      });

    this.createForm.controls.course_id.valueChanges
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe((courseId) => {
        this.createForm.controls.course_subject_id.setValue('', { emitEvent: false });
        this.createForm.controls.enrollment_id.setValue('', { emitEvent: false });
        this.courseSubjectOptions.set([]);
        this.enrollmentOptions.set([]);
        if (courseId) {
          this.loadCourseSubjects(courseId);
          this.loadEnrollmentsForCourse(courseId);
        }
      });
  }

  protected loadPage(cursor: string | null): void {
    this.loading.set(true);
    this.grading
      .listTermResults(cursor === null ? undefined : { cursor })
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (page: Page<TermResultResponse>) => {
          this.items.update((current) => (cursor === null ? page.items : [...current, ...page.items]));
          this.nextCursor.set(page.next_cursor);
          this.loading.set(false);
        },
        error: () => {
          this.loading.set(false);
        },
      });
  }

  protected loadMore(): void {
    const cursor = this.nextCursor();
    if (cursor) {
      this.loadPage(cursor);
    }
  }

  protected onSearch(value: string): void {
    this.searchTerm.set(value);
  }

  protected clearSearch(): void {
    this.searchTerm.set('');
  }

  protected gradeText(r: TermResultResponse): string {
    return formatGrade(r.quantitative_final, r.qualitative_final);
  }

  protected gradeTone(r: TermResultResponse): string {
    if (r.quantitative_final) {
      return quantitativeGradeTone(r.quantitative_final);
    }
    if (r.qualitative_final) {
      return qualitativeGradeTone(r.qualitative_final);
    }
    return 'bg-(--color-surface-sunken) text-(--color-text-muted)';
  }

  protected calculatedLabel(r: TermResultResponse): string {
    return formatDateTime(r.calculated_at);
  }

  protected termLabel(r: TermResultResponse): string {
    if (!r.term) return 'Sin lapso';
    const name = r.term.name ?? '';
    return name ? `Lapso ${r.term.term_number} · ${name}` : `Lapso ${r.term.term_number}`;
  }

  // ── Wizard de creación ──────────────────────────────

  protected openCreateDialog(): void {
    this.createError.set(null);
    this.currentStep.set(0);
    this.createForm.reset({
      school_year_id: '',
      term_id: '',
      course_id: '',
      course_subject_id: '',
      enrollment_id: '',
      quantitative_final: null,
      qualitative_final: '',
    });
    this.termOptions.set([]);
    this.courseSubjectOptions.set([]);
    this.enrollmentOptions.set([]);
    this.loadCreateDependencies();
    this.createOpen.set(true);
  }

  protected closeCreateDialog(): void {
    this.createOpen.set(false);
  }

  protected onNext(): void {
    if (!this.validateCurrentStep()) return;
    this.currentStep.update((n) => Math.min(n + 1, this.steps.length - 1));
  }

  protected onPrevious(): void {
    this.currentStep.update((n) => Math.max(n - 1, 0));
  }

  private validateCurrentStep(): boolean {
    const fields = FIELDS_BY_STEP[this.currentStep()] ?? [];
    const allValid = fields.every((name) => this.createForm.get(name)?.valid);
    if (!allValid) {
      fields.forEach((name) => this.createForm.get(name)?.markAsTouched());
    }
    return allValid;
  }

  protected submitCreate(): void {
    if (this.createForm.invalid) {
      this.createForm.markAllAsTouched();
      return;
    }
    const raw = this.createForm.getRawValue();
    const quantitative = raw.quantitative_final;
    const qualitative = (raw.qualitative_final || null) as QualitativeGrade | null;
    if (quantitative === null && !qualitative) {
      this.createError.set('Debes ingresar una nota final cuantitativa o cualitativa.');
      return;
    }
    this.createSubmitting.set(true);
    this.createError.set(null);
    const request: CreateTermResultRequest = {
      enrollment_id: raw.enrollment_id,
      course_subject_id: raw.course_subject_id,
      term_id: raw.term_id,
      quantitative_final: quantitative ?? undefined,
      qualitative_final: qualitative ?? undefined,
    };
    this.grading
      .createTermResult(request)
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (created) => {
          this.items.update((current) => [created, ...current]);
          this.createSubmitting.set(false);
          this.createOpen.set(false);
        },
        error: (err) => {
          this.createSubmitting.set(false);
          this.createError.set(err?.error?.message ?? 'No se pudo crear el resultado.');
        },
      });
  }

  private loadCreateDependencies(): void {
    this.academicCalendar
      .listSchoolYears({ limit: 50 })
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (page: Page<SchoolYearResponse>) => {
          this.schoolYearOptions.set(page.items.map((sy) => ({ value: sy.id, label: sy.name })));
        },
      });
    this.enrollment
      .listCourses({ limit: 100 })
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (page: Page<CourseResponse>) => {
          this.courseOptions.set(
            page.items.map((c) => ({
              value: c.id,
              label: `${c.academic_level?.name ?? 'Curso'} — Sección ${c.section}`,
            })),
          );
        },
      });
  }

  private loadTermsForYear(schoolYearId: string): void {
    this.academicCalendar
      .listTerms(schoolYearId, { limit: 10 })
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (page: Page<AcademicTermResponse>) => {
          this.termOptions.set(
            page.items.map((t) => ({
              value: t.id,
              label: t.name ?? `Lapso ${t.term_number}`,
            })),
          );
        },
      });
  }

  private loadCourseSubjects(courseId: string): void {
    this.enrollment
      .listCourseSubjects(courseId, { limit: 100 })
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (page: Page<CourseSubjectResponse>) => {
          this.courseSubjectOptions.set(
            page.items.map((cs) => ({
              value: cs.id,
              label: cs.subject?.name ?? 'Materia',
            })),
          );
        },
      });
  }

  private loadEnrollmentsForCourse(courseId: string): void {
    this.enrollment
      .listEnrollments({ course_id: courseId, limit: 100 })
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (page: Page<EnrollmentResponse>) => {
          this.enrollmentOptions.set(
            page.items.map((en) => ({
              value: en.id,
              label: en.student?.student_code ?? en.id,
            })),
          );
        },
      });
  }
}
