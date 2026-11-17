import { Component, DestroyRef, computed, inject, signal } from '@angular/core';
import { RouterLink } from '@angular/router';
import {
  FormControl,
  FormGroup,
  ReactiveFormsModule,
  Validators,
} from '@angular/forms';
import { takeUntilDestroyed } from '@angular/core/rxjs-interop';

import { getApiErrorMessage } from '@core/errors/api-error';
import { Permission } from '@core/auth/permissions';
import { SessionService } from '@core/session/session.service';
import { AcademicCalendarService } from '@features/academic-calendar/academic-calendar.service';
import { EnrollmentService } from '@features/enrollment/enrollment.service';
import { GradingService } from '@features/grading/grading.service';
import { GradingScopeService } from '@features/grading/grading-scope.service';
import {
  CreateEvaluationRequest,
  EvaluationResponse,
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

const PAGE_SIZE = 20;

const STEPS: ReadonlyArray<WizardStep> = [
  { id: 'when', label: 'Año y curso' },
  { id: 'who', label: 'Materia y docente' },
  { id: 'what', label: 'Detalles' },
];

const FIELDS_BY_STEP: ReadonlyArray<ReadonlyArray<string>> = [
  ['school_year_id', 'course_id'],
  ['course_subject_id', 'term_id'],
  ['title'],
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
  private readonly scope = inject(GradingScopeService);
  private readonly destroyRef = inject(DestroyRef);
  private readonly session = inject(SessionService);

  protected readonly canManage = computed(() => this.session.can(Permission.EvaluationManage));

  protected readonly items = signal<EvaluationResponse[]>([]);
  protected readonly page = signal(0);
  protected readonly totalPages = signal(0);
  protected readonly loading = signal(false);
  protected readonly loadError = signal<string | null>(null);
  protected readonly searchTerm = signal('');
  protected readonly searchControl = new FormControl('', { nonNullable: true });
  protected readonly viaHomeroomView = signal(false);

  protected readonly selectedCourseSubjectId = signal('');
  protected readonly hasMore = computed(() => this.page() < this.totalPages());
  protected readonly contextReady = computed(() => this.selectedCourseSubjectId() !== '');
  protected readonly isEmpty = computed(
    () => this.contextReady() && this.items().length === 0 && !this.loading() && !this.loadError(),
  );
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

  // ── Filtro de contexto (materia + lapso) ────────────────────────────────

  protected readonly courseOptions = signal<SelectOption[]>([]);
  protected readonly courseSubjectOptions = signal<SelectOption[]>([]);
  protected readonly termOptions = signal<SelectOption[]>([]);
  protected readonly termWeightTotal = signal<number | null>(null);
  private courseSubjectRegimes = new Map<string, string>();

  /**
   * Solo el régimen cuantitativo (Bachillerato) usa pesos porcentuales; en
   * Preescolar y Primaria el peso y el acumulado del lapso no se muestran.
   */
  protected readonly filterRegime = computed(
    () => this.courseSubjectRegimes.get(this.selectedCourseSubjectId()) ?? null,
  );
  protected readonly createRegime = computed(
    () => this.courseSubjectRegimes.get(this.createForm.controls.course_subject_id.value) ?? null,
  );

  protected readonly filterForm = new FormGroup({
    course_id: new FormControl('', { nonNullable: true, validators: [Validators.required] }),
    course_subject_id: new FormControl('', { nonNullable: true, validators: [Validators.required] }),
    term_id: new FormControl('', { nonNullable: true }),
  });

  // ── Estado del modal crear (wizard 3 pasos) ────────────

  protected readonly createOpen = signal(false);
  protected readonly createSubmitting = signal(false);
  protected readonly createError = signal<string | null>(null);
  protected readonly createFormId = 'create-evaluation-form';
  protected readonly currentStep = signal(0);
  protected readonly steps = STEPS;

  protected readonly schoolYearOptions = signal<SelectOption[]>([]);
  protected readonly createTermOptions = signal<SelectOption[]>([]);
  protected readonly createCourseOptions = signal<SelectOption[]>([]);
  protected readonly createCourseSubjectOptions = signal<SelectOption[]>([]);
  protected readonly teacherAssignmentOptions = signal<SelectOption[]>([]);

  protected readonly createForm = new FormGroup({
    school_year_id: new FormControl('', { nonNullable: true, validators: [Validators.required] }),
    course_id: new FormControl('', { nonNullable: true, validators: [Validators.required] }),
    course_subject_id: new FormControl('', { nonNullable: true, validators: [Validators.required] }),
    teacher_assignment_id: new FormControl(''),
    term_id: new FormControl('', { nonNullable: true, validators: [Validators.required] }),
    title: new FormControl('', { nonNullable: true, validators: [Validators.required, Validators.maxLength(150)] }),
    description: new FormControl('', { nonNullable: true }),
    weight_percentage: new FormControl<number | null>(null, { validators: [Validators.min(0.01), Validators.max(100)] }),
    due_on: new FormControl('', { nonNullable: true }),
  });

  constructor() {
    this.searchControl.valueChanges
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe((value) => {
        this.searchTerm.set(value);
      });

    this.loadCourseOptions();

    this.filterForm.controls.course_id.valueChanges
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe((courseId) => {
        this.filterForm.controls.course_subject_id.setValue('', { emitEvent: false });
        this.filterForm.controls.term_id.setValue('', { emitEvent: false });
        this.selectedCourseSubjectId.set('');
        this.courseSubjectOptions.set([]);
        this.termOptions.set([]);
        this.resetList();
        if (courseId) {
          this.loadFilterCourseSubjects(courseId);
          this.loadFilterTerms(courseId);
        }
      });

    this.filterForm.controls.course_subject_id.valueChanges
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe((courseSubjectId) => {
        this.selectedCourseSubjectId.set(courseSubjectId);
        this.reload();
      });
    this.filterForm.controls.term_id.valueChanges
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe(() => this.reload());

    this.createForm.controls.school_year_id.valueChanges
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe((syId) => {
        this.createForm.controls.term_id.setValue('', { emitEvent: false });
        this.createTermOptions.set([]);
        if (syId) this.loadCreateTerms(syId);
      });

    this.createForm.controls.course_id.valueChanges
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe((courseId) => {
        this.createForm.controls.course_subject_id.setValue('', { emitEvent: false });
        this.createForm.controls.teacher_assignment_id.setValue('', { emitEvent: false });
        this.createCourseSubjectOptions.set([]);
        this.teacherAssignmentOptions.set([]);
        if (courseId) this.loadCreateCourseSubjects(courseId);
      });

    this.createForm.controls.course_subject_id.valueChanges
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe((csId) => {
        this.createForm.controls.teacher_assignment_id.setValue('', { emitEvent: false });
        this.teacherAssignmentOptions.set([]);
        if (csId) this.loadTeacherAssignments(csId);
      });
  }

  // ── Listado ──────────────────────────────────────────────────────────────

  protected reload(): void {
    this.loadTermWeight();
    if (!this.filterForm.controls.course_subject_id.value) {
      this.resetList();
      return;
    }
    this.loadPage(1);
  }

  protected loadPage(page: number): void {
    const courseSubjectId = this.filterForm.controls.course_subject_id.value;
    if (!courseSubjectId) return;
    this.loading.set(true);
    this.loadError.set(null);
    const termId = this.filterForm.controls.term_id.value || undefined;
    this.grading
      .listEvaluations(courseSubjectId, { term_id: termId, page, page_size: PAGE_SIZE })
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (response) => {
          this.items.update((current) =>
            page === 1 ? response.items : [...current, ...response.items],
          );
          this.page.set(response.page);
          this.totalPages.set(response.total_pages);
          this.viaHomeroomView.set(response.via_homeroom_view);
          this.loading.set(false);
        },
        error: (err) => {
          this.loadError.set(getApiErrorMessage(err, 'No se pudieron cargar las evaluaciones.'));
          this.loading.set(false);
        },
      });
  }
  protected retryLoad(): void {
    this.loadError.set(null);
    this.loadPage(1);
  }


  protected loadMore(): void {
    if (this.hasMore()) {
      this.loadPage(this.page() + 1);
    }
  }

  private resetList(): void {
    this.items.set([]);
    this.page.set(0);
    this.totalPages.set(0);
    this.viaHomeroomView.set(false);
  }

  protected clearSearch(): void {
    this.searchControl.setValue('');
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

  /** Pesos acumulados del lapso; solo Bachillerato pondera evaluaciones. */
  protected weightLabel(): string {
    const total = this.termWeightTotal();
    return total === null ? '—' : `${total.toFixed(2)}% / 100%`;
  }

  private loadTermWeight(): void {
    const courseSubjectId = this.filterForm.controls.course_subject_id.value;
    const termId = this.filterForm.controls.term_id.value;
    const regime = this.courseSubjectRegimes.get(courseSubjectId);
    if (!courseSubjectId || !termId || regime !== 'quantitative_1_20') {
      this.termWeightTotal.set(null);
      return;
    }
    this.grading
      .listEvaluations(courseSubjectId, { term_id: termId, page: 1, page_size: 100 })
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
      title: '',
      description: '',
      weight_percentage: null,
      due_on: '',
    });
    this.createTermOptions.set([]);
    this.createCourseSubjectOptions.set([]);
    this.teacherAssignmentOptions.set([]);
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
      term_id: raw.term_id,
      teacher_assignment_id: raw.teacher_assignment_id || undefined,
      title: raw.title.trim(),
      description: raw.description.trim() || undefined,
      weight_percentage: raw.weight_percentage ?? undefined,
      due_on: raw.due_on || undefined,
    };
    this.grading
      .createEvaluation(raw.course_subject_id, request)
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: () => {
          this.createSubmitting.set(false);
          this.createOpen.set(false);
          this.filterForm.controls.course_id.setValue(raw.course_id, { emitEvent: false });
          this.filterForm.controls.course_subject_id.setValue(raw.course_subject_id, {
            emitEvent: false,
          });
          this.filterForm.controls.term_id.setValue(raw.term_id, { emitEvent: false });
          this.selectedCourseSubjectId.set(raw.course_subject_id);
          this.reload();
        },
        error: (err) => {
          this.createSubmitting.set(false);
          this.createError.set(getApiErrorMessage(err, 'No se pudo crear la evaluación.'));
        },
      });
  }

  private loadCourseOptions(): void {
    this.academicCalendar
      .listSchoolYears({ page: 1, page_size: 50 })
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (page) => {
          this.schoolYearOptions.set(page.items.map((sy) => ({ value: sy.id, label: sy.name })));
        },
      });
    this.scope
      .courseOptions()
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (courses) => {
          const options = courses.map((course) => ({
            value: course.id,
            label: course.label,
          }));
          this.courseOptions.set(options);
          this.createCourseOptions.set(options);
          // El Docente Guía con un solo curso lo tiene listo para trabajar.
          if (this.scope.isTeacher() && options.length === 1) {
            this.filterForm.controls.course_id.setValue(options[0].value, { emitEvent: false });
            this.createForm.controls.course_id.setValue(options[0].value, { emitEvent: false });
            this.loadFilterCourseSubjects(options[0].value);
            this.loadFilterTerms(options[0].value);
          }
        },
      });
  }

  private loadFilterCourseSubjects(courseId: string): void {
    this.scope
      .courseSubjects(courseId)
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (subjects) => {
          this.courseSubjectRegimes = new Map(subjects.map((cs) => [cs.id, cs.regime]));
          this.courseSubjectOptions.set(
            subjects.map((cs) => ({ value: cs.id, label: cs.label })),
          );
          const firstWritable = subjects.find((cs) => cs.can_write);
          if (this.scope.isTeacher() && firstWritable) {
            this.filterForm.controls.course_subject_id.setValue(firstWritable.id, {
              emitEvent: false,
            });
            this.selectedCourseSubjectId.set(firstWritable.id);
            this.reload();
          }
        },
      });
  }

  private loadFilterTerms(courseId: string): void {
    this.scope
      .terms(courseId)
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (terms) => {
          this.termOptions.set([{ value: '', label: 'Todos los lapsos' }, ...terms]);
        },
      });
  }

  private loadCreateCourseSubjects(courseId: string): void {
    this.scope
      .courseSubjects(courseId)
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (subjects) => {
          this.courseSubjectRegimes = new Map([
            ...this.courseSubjectRegimes,
            ...subjects.map((cs) => [cs.id, cs.regime] as const),
          ]);
          this.createCourseSubjectOptions.set(
            subjects.map((cs) => ({ value: cs.id, label: cs.label })),
          );
        },
      });
  }

  private loadCreateTerms(schoolYearId: string): void {
    this.academicCalendar
      .listTerms(schoolYearId)
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (terms) => {
          this.createTermOptions.set(
            terms.map((t) => ({ value: t.id, label: t.name ?? `Lapso ${t.term_number}` })),
          );
        },
      });
  }

  private loadTeacherAssignments(courseSubjectId: string): void {
    this.enrollment
      .listTeacherAssignments({ course_subject_id: courseSubjectId, page: 1, page_size: 20 })
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (page) => {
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
