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
import { personDisplayName } from '@core/utils/person-name';
import { AcademicCalendarService } from '@features/academic-calendar/academic-calendar.service';
import { EnrollmentService } from '@features/enrollment/enrollment.service';
import { GradingService } from '@features/grading/grading.service';
import { GradingScopeService } from '@features/grading/grading-scope.service';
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
  gradingRegimeLabel,
  qualitativeGradeLabel,
  qualitativeGradeTone,
  quantitativeGradeTone,
} from '@features/grading/utils/grading-presentation';
import { SelectComponent, SelectOption } from '@shared/select/select.component';
import { TextInputComponent } from '@shared/text-input/text-input.component';
import { WizardFormDialogComponent } from '@shared/wizard-form-dialog/wizard-form-dialog.component';
import { WizardStep } from '@shared/wizard-steps/wizard-steps.component';
import { IconComponent } from '@shared/icon/icon.component';

const PAGE_SIZE = 20;

const QUALITATIVE_GRADE_OPTIONS: ReadonlyArray<SelectOption> = [
  { value: 'E', label: 'E — Excelente' },
  { value: 'B', label: 'B — Bien' },
  { value: 'R', label: 'R — Regular' },
  { value: 'A', label: 'A — Aceptable' },
];

const DESCRIPTIVE_OPTIONS: ReadonlyArray<SelectOption> = [
  { value: 'initiated', label: 'Iniciado' },
  { value: 'in_progress', label: 'En proceso' },
  { value: 'consolidated', label: 'Consolidado' },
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
    IconComponent,
  ],
  templateUrl: './grades-list.component.html',
  styleUrl: './grades-list.component.scss',
})
export class GradesListComponent {
  private readonly grading = inject(GradingService);
  private readonly academicCalendar = inject(AcademicCalendarService);
  private readonly enrollment = inject(EnrollmentService);
  private readonly scope = inject(GradingScopeService);
  private readonly destroyRef = inject(DestroyRef);
  private readonly session = inject(SessionService);

  protected readonly canManage = computed(() => this.session.can(Permission.GradeManage));

  protected readonly items = signal<GradeResponse[]>([]);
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
    return this.items().filter((g) => {
      const title = g.evaluation?.title ?? '';
      const obs = g.observation ?? '';
      const student = `${this.studentLabel(g)} ${g.student?.student_code ?? ''}`;
      return `${title} ${obs} ${student}`.toLowerCase().includes(term);
    });
  });

  protected readonly homeroomCount = computed(
    () => this.items().filter((g) => g.via_homeroom_view).length,
  );

  // ── Filtro de contexto (materia + lapso) ────────────────────────────────

  protected readonly courseOptions = signal<SelectOption[]>([]);
  protected readonly courseSubjectOptions = signal<SelectOption[]>([]);
  protected readonly termOptions = signal<SelectOption[]>([]);

  protected readonly filterForm = new FormGroup({
    course_id: new FormControl('', { nonNullable: true, validators: [Validators.required] }),
    course_subject_id: new FormControl('', { nonNullable: true, validators: [Validators.required] }),
    term_id: new FormControl('', { nonNullable: true }),
  });

  // ── Estado del modal crear (wizard 3 pasos) ────────────

  protected readonly createOpen = signal(false);
  protected readonly createSubmitting = signal(false);
  protected readonly createError = signal<string | null>(null);
  protected readonly createFormId = 'create-grade-form';
  protected readonly currentStep = signal(0);
  protected readonly steps = STEPS;
  protected readonly qualitativeOptions = QUALITATIVE_GRADE_OPTIONS;
  protected readonly descriptiveOptions = DESCRIPTIVE_OPTIONS;
  protected readonly selectedCreateRegime = signal('');
  private createCourseSubjectRegimes = new Map<string, string>();

  protected readonly schoolYearOptions = signal<SelectOption[]>([]);
  protected readonly createCourseOptions = signal<SelectOption[]>([]);
  protected readonly createCourseSubjectOptions = signal<SelectOption[]>([]);
  protected readonly evaluationOptions = signal<SelectOption[]>([]);
  protected readonly enrollmentOptions = signal<SelectOption[]>([]);

  protected readonly createForm = new FormGroup({
    school_year_id: new FormControl('', { nonNullable: true, validators: [Validators.required] }),
    course_id: new FormControl('', { nonNullable: true, validators: [Validators.required] }),
    course_subject_id: new FormControl('', { nonNullable: true, validators: [Validators.required] }),
    evaluation_id: new FormControl('', { nonNullable: true, validators: [Validators.required] }),
    enrollment_id: new FormControl('', { nonNullable: true, validators: [Validators.required] }),
    quantitative_grade: new FormControl<number | null>(null, { validators: [Validators.min(1), Validators.max(20)] }),
    qualitative_ebra: new FormControl(''),
    descriptive_progress: new FormControl(''),
    observation: new FormControl('', { nonNullable: true }),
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

    this.createForm.controls.course_id.valueChanges
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe((courseId) => {
        this.createForm.controls.course_subject_id.setValue('', { emitEvent: false });
        this.createForm.controls.evaluation_id.setValue('', { emitEvent: false });
        this.createForm.controls.enrollment_id.setValue('', { emitEvent: false });
        this.createCourseSubjectOptions.set([]);
        this.evaluationOptions.set([]);
        this.enrollmentOptions.set([]);
        if (courseId) {
          this.loadCreateCourseSubjects(courseId);
          this.loadEnrollmentsForCourse(courseId);
        }
      });

    this.createForm.controls.course_subject_id.valueChanges
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe((csId) => {
        this.createForm.controls.evaluation_id.setValue('', { emitEvent: false });
        this.evaluationOptions.set([]);
        this.selectedCreateRegime.set(
          csId ? (this.createCourseSubjectRegimes.get(csId) ?? '') : '',
        );
        if (csId) this.loadEvaluations(csId);
      });
  }

  // ── Listado ──────────────────────────────────────────────────────────────

  protected reload(): void {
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
      .listCourseSubjectGrades(courseSubjectId, { term_id: termId, page, page_size: PAGE_SIZE })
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
          this.loadError.set(getApiErrorMessage(err, 'No se pudieron cargar las notas.'));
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

  protected gradeText(g: GradeResponse): string {
    return formatGrade(g.quantitative_grade, g.qualitative_ebra, g.descriptive_progress);
  }

  protected gradeTone(g: GradeResponse): string {
    if (g.quantitative_grade) {
      return quantitativeGradeTone(g.quantitative_grade);
    }
    if (g.qualitative_ebra) {
      return qualitativeGradeTone(g.qualitative_ebra);
    }
    if (g.descriptive_progress) {
      return descriptiveProgressTone(g.descriptive_progress);
    }
    return 'bg-(--color-surface-sunken) text-(--color-text-muted)';
  }

  protected studentLabel(g: GradeResponse): string {
    return personDisplayName(g.student?.first_names, g.student?.last_names);
  }

  protected studentCode(g: GradeResponse): string {
    return g.student?.student_code ?? '';
  }

  protected subjectLabel(g: GradeResponse): string {
    return g.subject_name ?? '';
  }

  protected termLabel(g: GradeResponse): string {
    if (!g.term) return '';
    const name = g.term.name ?? '';
    return name ? `Lapso ${g.term.term_number} · ${name}` : `Lapso ${g.term.term_number}`;
  }

  protected qualitativeLabel(letter: NonNullable<GradeResponse['qualitative_ebra']>): string {
    return qualitativeGradeLabel(letter);
  }

  protected gradedAtLabel(g: GradeResponse): string {
    return formatDateTime(g.graded_at);
  }

  protected evaluationTitle(g: GradeResponse): string {
    return g.evaluation?.title ?? 'Sin evaluación asociada';
  }

  protected regimeLabel(regime: string): string {
    return gradingRegimeLabel(regime);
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
      qualitative_ebra: '',
      descriptive_progress: '',
      observation: '',
    });
    this.createCourseSubjectOptions.set([]);
    this.evaluationOptions.set([]);
    this.enrollmentOptions.set([]);
    this.selectedCreateRegime.set('');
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
    const regime = this.selectedCreateRegime();
    const request: GradeRequest = {};
    if (regime === 'quantitative_1_20') {
      if (raw.quantitative_grade === null) {
        this.createError.set('Ingresa la nota numérica (1.00–20.00).');
        return;
      }
      request.quantitative_grade = raw.quantitative_grade;
    } else if (regime === 'qualitative_primary') {
      if (!raw.qualitative_ebra) {
        this.createError.set('Selecciona la letra EBRA.');
        return;
      }
      request.qualitative_ebra = raw.qualitative_ebra as QualitativeEbra;
    } else if (regime === 'descriptive') {
      if (!raw.descriptive_progress) {
        this.createError.set('Selecciona el progreso descriptivo.');
        return;
      }
      request.descriptive_progress = raw.descriptive_progress as DescriptiveProgress;
    } else {
      this.createError.set('Selecciona una materia del curso para conocer su régimen.');
      return;
    }
    if (raw.observation.trim()) {
      request.observation = raw.observation.trim();
    }

    this.createSubmitting.set(true);
    this.createError.set(null);
    this.grading
      .upsertGrade(raw.evaluation_id, raw.enrollment_id, request)
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: () => {
          this.createSubmitting.set(false);
          this.createOpen.set(false);
          this.filterForm.controls.course_id.setValue(raw.course_id, { emitEvent: false });
          this.filterForm.controls.course_subject_id.setValue(raw.course_subject_id, {
            emitEvent: false,
          });
          this.selectedCourseSubjectId.set(raw.course_subject_id);
          this.reload();
        },
        error: (err) => {
          this.createSubmitting.set(false);
          this.createError.set(getApiErrorMessage(err, 'No se pudo registrar la nota.'));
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
          const options = courses.map((course) => ({ value: course.id, label: course.label }));
          this.courseOptions.set(options);
          this.createCourseOptions.set(options);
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
          this.courseSubjectOptions.set(subjects.map((cs) => ({ value: cs.id, label: cs.label })));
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
          this.createCourseSubjectRegimes = new Map(subjects.map((cs) => [cs.id, cs.regime]));
          this.createCourseSubjectOptions.set(
            subjects.map((cs) => ({ value: cs.id, label: cs.label })),
          );
        },
      });
  }

  private loadEvaluations(courseSubjectId: string): void {
    this.grading
      .listEvaluations(courseSubjectId, { status: 'published', page: 1, page_size: 50 })
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (response) => {
          this.evaluationOptions.set(
            response.items.map((e) => ({
              value: e.id,
              label: `#${e.evaluation_number} · ${e.title}`,
            })),
          );
        },
      });
  }

  private loadEnrollmentsForCourse(courseId: string): void {
    this.enrollment
      .listEnrollments({ course_id: courseId, page: 1, page_size: 100 })
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (page) => {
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
