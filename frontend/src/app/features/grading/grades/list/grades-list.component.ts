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
import { SchoolYearResponse } from '@features/academic-calendar/academic-calendar.types';
import { EnrollmentService } from '@features/enrollment/enrollment.service';
import {
  CourseResponse,
  CourseSubjectResponse,
  EnrollmentResponse,
  Page,
} from '@features/enrollment/enrollment.types';
import { GradingService } from '@features/grading/grading.service';
import {
  CreateGradeRequest,
  EvaluationResponse,
  GradeResponse,
  QualitativeGrade,
} from '@features/grading/grading.types';
import {
  formatDateTime,
  formatGrade,
  qualitativeGradeLabel,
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
  { id: 'when', label: 'Año y curso' },
  { id: 'who', label: 'Materia' },
  { id: 'what', label: 'Estudiante, evaluación y nota' },
];

const FIELDS_BY_STEP: ReadonlyArray<ReadonlyArray<string>> = [
  ['school_year_id', 'course_id'],
  ['course_subject_id'],
  ['evaluation_id', 'enrollment_id'],
];

@Component({
  selector: 'stl-grades-list',
  imports: [
    RouterLink,
    ReactiveFormsModule,
    TextInputComponent,
    SelectComponent,
    WizardFormDialogComponent,
  ],
  templateUrl: './grades-list.component.html',
  styleUrl: './grades-list.component.scss',
})
export class GradesListComponent {
  private readonly grading = inject(GradingService);
  private readonly academicCalendar = inject(AcademicCalendarService);
  private readonly enrollment = inject(EnrollmentService);
  private readonly destroyRef = inject(DestroyRef);

  protected readonly items = signal<GradeResponse[]>([]);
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
    return this.items().filter((g) => {
      const title = g.evaluation?.title ?? '';
      const obs = g.observation ?? '';
      return `${title} ${obs}`.toLowerCase().includes(term);
    });
  });

  protected readonly homeroomCount = computed(
    () => this.items().filter((g) => g.via_homeroom_view).length,
  );

  // ── Estado del modal crear (wizard 3 pasos) ────────────

  protected readonly createOpen = signal(false);
  protected readonly createSubmitting = signal(false);
  protected readonly createError = signal<string | null>(null);
  protected readonly createFormId = 'create-grade-form';
  protected readonly currentStep = signal(0);
  protected readonly steps = STEPS;
  protected readonly qualitativeOptions = QUALITATIVE_GRADE_OPTIONS;

  protected readonly schoolYearOptions = signal<SelectOption[]>([]);
  protected readonly courseOptions = signal<SelectOption[]>([]);
  protected readonly courseSubjectOptions = signal<SelectOption[]>([]);
  protected readonly evaluationOptions = signal<SelectOption[]>([]);
  protected readonly enrollmentOptions = signal<SelectOption[]>([]);

  protected readonly createForm = new FormGroup({
    school_year_id: new FormControl('', { nonNullable: true, validators: [Validators.required] }),
    course_id: new FormControl('', { nonNullable: true, validators: [Validators.required] }),
    course_subject_id: new FormControl('', { nonNullable: true, validators: [Validators.required] }),
    evaluation_id: new FormControl('', { nonNullable: true, validators: [Validators.required] }),
    enrollment_id: new FormControl('', { nonNullable: true, validators: [Validators.required] }),
    quantitative_grade: new FormControl<number | null>(null, { validators: [Validators.min(0), Validators.max(20)] }),
    qualitative_grade: new FormControl<string>(''),
    observation: new FormControl('', { nonNullable: true }),
  });

  constructor() {
    this.loadPage(null);

    this.createForm.controls.course_id.valueChanges
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe((courseId) => {
        this.createForm.controls.course_subject_id.setValue('', { emitEvent: false });
        this.createForm.controls.evaluation_id.setValue('', { emitEvent: false });
        this.createForm.controls.enrollment_id.setValue('', { emitEvent: false });
        this.courseSubjectOptions.set([]);
        this.evaluationOptions.set([]);
        this.enrollmentOptions.set([]);
        if (courseId) {
          this.loadCourseSubjects(courseId);
          this.loadEnrollmentsForCourse(courseId);
        }
      });

    this.createForm.controls.course_subject_id.valueChanges
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe((csId) => {
        this.createForm.controls.evaluation_id.setValue('', { emitEvent: false });
        this.evaluationOptions.set([]);
        if (csId) this.loadEvaluations(csId);
      });
  }

  protected loadPage(cursor: string | null): void {
    this.loading.set(true);
    this.grading
      .listGrades(cursor === null ? undefined : { cursor })
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (page: Page<GradeResponse>) => {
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

  protected gradeText(g: GradeResponse): string {
    return formatGrade(g.quantitative_grade, g.qualitative_grade);
  }

  protected gradeTone(g: GradeResponse): string {
    if (g.quantitative_grade) {
      return quantitativeGradeTone(g.quantitative_grade);
    }
    if (g.qualitative_grade) {
      return qualitativeGradeTone(g.qualitative_grade);
    }
    return 'bg-(--color-surface-sunken) text-(--color-text-muted)';
  }

  protected qualitativeLabel(letter: NonNullable<GradeResponse['qualitative_grade']>): string {
    return qualitativeGradeLabel(letter);
  }

  protected gradedAtLabel(g: GradeResponse): string {
    return formatDateTime(g.graded_at);
  }

  protected evaluationTitle(g: GradeResponse): string {
    return g.evaluation?.title ?? 'Sin evaluación asociada';
  }

  // ── Wizard de creación ──────────────────────────────

  protected openCreateDialog(): void {
    this.createError.set(null);
    this.currentStep.set(0);
    this.createForm.reset({
      school_year_id: '',
      course_id: '',
      course_subject_id: '',
      evaluation_id: '',
      enrollment_id: '',
      quantitative_grade: null,
      qualitative_grade: '',
      observation: '',
    });
    this.courseSubjectOptions.set([]);
    this.evaluationOptions.set([]);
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
    const quantitative = raw.quantitative_grade;
    const qualitative = (raw.qualitative_grade || null) as QualitativeGrade | null;
    if (quantitative === null && !qualitative) {
      this.createError.set('Debes ingresar una nota cuantitativa o cualitativa.');
      return;
    }
    this.createSubmitting.set(true);
    this.createError.set(null);
    const request: CreateGradeRequest = {
      enrollment_id: raw.enrollment_id,
      course_subject_id: raw.course_subject_id,
      evaluation_id: raw.evaluation_id,
      quantitative_grade: quantitative ?? undefined,
      qualitative_grade: qualitative ?? undefined,
      observation: raw.observation.trim() || undefined,
    };
    this.grading
      .createGrade(request)
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (created) => {
          this.items.update((current) => [created, ...current]);
          this.createSubmitting.set(false);
          this.createOpen.set(false);
        },
        error: (err) => {
          this.createSubmitting.set(false);
          this.createError.set(err?.error?.message ?? 'No se pudo crear la nota.');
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

  private loadEvaluations(courseSubjectId: string): void {
    this.grading
      .listEvaluations({ course_subject_id: courseSubjectId, limit: 50 })
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (page: Page<EvaluationResponse>) => {
          this.evaluationOptions.set(
            page.items.map((e) => ({
              value: e.id,
              label: `#${e.evaluation_number} · ${e.title}`,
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
