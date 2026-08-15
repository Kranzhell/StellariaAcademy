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
  Page,
  TeacherAssignmentResponse,
} from '@features/enrollment/enrollment.types';
import { GradingService } from '@features/grading/grading.service';
import {
  CreateEvaluationRequest,
  EvaluationResponse,
  EvaluationStatus,
} from '@features/grading/grading.types';
import {
  evaluationStatusLabel,
  evaluationStatusTone,
  formatDate,
} from '@features/grading/utils/grading-presentation';
import { SelectComponent, SelectOption } from '@shared/select/select.component';
import { TextInputComponent } from '@shared/text-input/text-input.component';
import { DateInputComponent } from '@shared/date-input/date-input.component';
import { WizardFormDialogComponent } from '@shared/wizard-form-dialog/wizard-form-dialog.component';
import { WizardStep } from '@shared/wizard-steps/wizard-steps.component';

const EVALUATION_STATUS_OPTIONS: ReadonlyArray<SelectOption> = [
  { value: 'draft', label: 'Borrador' },
  { value: 'published', label: 'Publicada' },
  { value: 'closed', label: 'Cerrada' },
  { value: 'cancelled', label: 'Cancelada' },
];

const STEPS: ReadonlyArray<WizardStep> = [
  { id: 'when', label: 'Año y curso' },
  { id: 'who', label: 'Materia y docente' },
  { id: 'what', label: 'Detalles' },
];

const FIELDS_BY_STEP: ReadonlyArray<ReadonlyArray<string>> = [
  ['school_year_id', 'course_id'],
  ['course_subject_id', 'term_id'],
  ['title', 'evaluation_number'],
];

@Component({
  selector: 'stl-evaluations-list',
  imports: [
    RouterLink,
    ReactiveFormsModule,
    TextInputComponent,
    SelectComponent,
    DateInputComponent,
    WizardFormDialogComponent,
  ],
  templateUrl: './evaluations-list.component.html',
  styleUrl: './evaluations-list.component.scss',
})
export class EvaluationsListComponent {
  private readonly grading = inject(GradingService);
  private readonly academicCalendar = inject(AcademicCalendarService);
  private readonly enrollment = inject(EnrollmentService);
  private readonly destroyRef = inject(DestroyRef);

  protected readonly items = signal<EvaluationResponse[]>([]);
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
    return this.items().filter((e) => e.title.toLowerCase().includes(term));
  });

  // ── Estado del modal crear (wizard 3 pasos) ────────────

  protected readonly createOpen = signal(false);
  protected readonly createSubmitting = signal(false);
  protected readonly createError = signal<string | null>(null);
  protected readonly createFormId = 'create-evaluation-form';
  protected readonly currentStep = signal(0);
  protected readonly steps = STEPS;
  protected readonly statusOptions = EVALUATION_STATUS_OPTIONS;

  protected readonly schoolYearOptions = signal<SelectOption[]>([]);
  protected readonly termOptions = signal<SelectOption[]>([]);
  protected readonly courseOptions = signal<SelectOption[]>([]);
  protected readonly courseSubjectOptions = signal<SelectOption[]>([]);
  protected readonly teacherAssignmentOptions = signal<SelectOption[]>([]);

  protected readonly createForm = new FormGroup({
    school_year_id: new FormControl('', { nonNullable: true, validators: [Validators.required] }),
    course_id: new FormControl('', { nonNullable: true, validators: [Validators.required] }),
    course_subject_id: new FormControl('', { nonNullable: true, validators: [Validators.required] }),
    teacher_assignment_id: new FormControl(''),
    term_id: new FormControl('', { nonNullable: true, validators: [Validators.required] }),
    evaluation_number: new FormControl(1, { nonNullable: true, validators: [Validators.required, Validators.min(1)] }),
    title: new FormControl('', { nonNullable: true, validators: [Validators.required, Validators.maxLength(200)] }),
    description: new FormControl('', { nonNullable: true }),
    weight_percentage: new FormControl<number | null>(null, { validators: [Validators.min(0), Validators.max(100)] }),
    due_on: new FormControl('', { nonNullable: true }),
    status: new FormControl<EvaluationStatus>('draft', { nonNullable: true }),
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
        this.createForm.controls.teacher_assignment_id.setValue('', { emitEvent: false });
        this.courseSubjectOptions.set([]);
        this.teacherAssignmentOptions.set([]);
        if (courseId) this.loadCourseSubjects(courseId);
      });

    this.createForm.controls.course_subject_id.valueChanges
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe((csId) => {
        this.createForm.controls.teacher_assignment_id.setValue('', { emitEvent: false });
        this.teacherAssignmentOptions.set([]);
        if (csId) this.loadTeacherAssignments(csId);
      });
  }

  protected loadPage(cursor: string | null): void {
    this.loading.set(true);
    this.grading
      .listEvaluations(cursor === null ? undefined : { cursor })
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (page: Page<EvaluationResponse>) => {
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

  protected statusLabel(s: EvaluationResponse['status']): string {
    return evaluationStatusLabel(s);
  }

  protected statusTone(s: EvaluationResponse['status']): string {
    return evaluationStatusTone(s);
  }

  protected dueOnLabel(e: EvaluationResponse): string {
    return formatDate(e.due_on);
  }

  // ── Wizard de creación ──────────────────────────────

  protected openCreateDialog(): void {
    this.createError.set(null);
    this.currentStep.set(0);
    this.createForm.reset({
      school_year_id: '',
      course_id: '',
      course_subject_id: '',
      teacher_assignment_id: '',
      term_id: '',
      evaluation_number: 1,
      title: '',
      description: '',
      weight_percentage: null,
      due_on: '',
      status: 'draft',
    });
    this.termOptions.set([]);
    this.courseSubjectOptions.set([]);
    this.teacherAssignmentOptions.set([]);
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
    this.createSubmitting.set(true);
    this.createError.set(null);
    const raw = this.createForm.getRawValue();
    const request: CreateEvaluationRequest = {
      course_subject_id: raw.course_subject_id,
      term_id: raw.term_id,
      teacher_assignment_id: raw.teacher_assignment_id || undefined,
      evaluation_number: Number(raw.evaluation_number),
      title: raw.title.trim(),
      description: raw.description.trim() || undefined,
      weight_percentage: raw.weight_percentage ?? undefined,
      due_on: raw.due_on || undefined,
      status: raw.status,
    };
    this.grading
      .createEvaluation(request)
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (created) => {
          this.items.update((current) => [created, ...current]);
          this.createSubmitting.set(false);
          this.createOpen.set(false);
        },
        error: (err) => {
          this.createSubmitting.set(false);
          this.createError.set(err?.error?.message ?? 'No se pudo crear la evaluación.');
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

  private loadTeacherAssignments(courseSubjectId: string): void {
    this.enrollment
      .listTeacherAssignments({ course_subject_id: courseSubjectId, limit: 20 })
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (page: Page<TeacherAssignmentResponse>) => {
          this.teacherAssignmentOptions.set(
            page.items.map((ta) => ({
              value: ta.id,
              label: ta.employee
                ? `${ta.employee.employee_code ?? '—'} · ${ta.role}`
                : 'Asignación',
            })),
          );
        },
      });
  }
}
