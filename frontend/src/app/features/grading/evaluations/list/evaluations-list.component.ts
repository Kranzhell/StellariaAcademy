import { DOCUMENT } from '@angular/common';
import { Component, DestroyRef, computed, inject, signal } from '@angular/core';
import { ActivatedRoute, Router, RouterLink } from '@angular/router';
import {
  FormControl,
  FormGroup,
  ReactiveFormsModule,
  Validators,
} from '@angular/forms';
import { takeUntilDestroyed } from '@angular/core/rxjs-interop';

import { getApiErrorMessage, getApiErrorStatus } from '@core/errors/api-error';
import { Permission } from '@core/auth/permissions';
import { SessionService } from '@core/session/session.service';
import { fetchAllPages } from '@core/utils/fetch-all-pages.util';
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
} from '@features/grading/utils/grading-presentation';
import { SelectComponent, SelectOption } from '@shared/select/select.component';
import { TextInputComponent } from '@shared/text-input/text-input.component';
import { FormDialogComponent } from '@shared/form-dialog/form-dialog.component';
import { IconComponent } from '@shared/icon/icon.component';

const PAGE_SIZE = 20;

/** Un `status === 0` significa LAN caída: el mensaje debe decir qué hacer. */
const LAN_ERROR =
  'No se pudo conectar con el servidor del colegio. Revisa la red local e inténtalo de nuevo (LAN).';

/** Id nativo de cada campo, para llevar el foco al primer inválido. */
const FIELD_IDS: Readonly<Record<string, string>> = {
  school_year_id: 'eval-school-year',
  course_id: 'eval-course',
  course_subject_id: 'eval-course-subject',
  term_id: 'eval-term',
  title: 'eval-title',
  weight_percentage: 'eval-weight',
};

@Component({
  selector: 'stl-evaluations-list',
  imports: [
    RouterLink,
    ReactiveFormsModule,
    TextInputComponent,
    SelectComponent,
    FormDialogComponent,
    IconComponent,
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
  private readonly route = inject(ActivatedRoute);
  private readonly router = inject(Router);
  private readonly document = inject(DOCUMENT);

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

  /** Contexto restaurado desde la URL (deep-link). */
  private readonly pendingCourseId: string;
  private readonly pendingSubjectId: string;
  private readonly pendingTermId: string;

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

  // ── Estado del modal crear (diálogo directo, sin stepper) ────────────────

  protected readonly createOpen = signal(false);
  protected readonly createSubmitting = signal(false);
  protected readonly createError = signal<string | null>(null);
  protected readonly createFormId = 'create-evaluation-form';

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
    auto_publish: new FormControl(false, { nonNullable: true }),
  });

  constructor() {
    const params = this.route.snapshot.queryParamMap;
    this.pendingCourseId = params.get('course_id') ?? '';
    this.pendingSubjectId = params.get('course_subject_id') ?? '';
    this.pendingTermId = params.get('term_id') ?? '';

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
        this.syncQueryParams();
      });

    this.filterForm.controls.course_subject_id.valueChanges
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe((courseSubjectId) => {
        this.selectedCourseSubjectId.set(courseSubjectId);
        this.syncQueryParams();
        this.reload();
      });
    this.filterForm.controls.term_id.valueChanges
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe(() => {
        this.syncQueryParams();
        this.reload();
      });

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

  /** Mantiene el contexto de la lista en la URL (patrón de gradebook). */
  private syncQueryParams(): void {
    void this.router.navigate([], {
      relativeTo: this.route,
      queryParams: {
        course_id: this.filterForm.controls.course_id.value || null,
        course_subject_id: this.filterForm.controls.course_subject_id.value || null,
        term_id: this.filterForm.controls.term_id.value || null,
      },
      queryParamsHandling: 'merge',
      replaceUrl: true,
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
          this.loadError.set(
            getApiErrorStatus(err) === 0 ? LAN_ERROR : getApiErrorMessage(err, 'No se pudieron cargar las evaluaciones.'),
          );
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
    fetchAllPages((page) =>
      this.grading.listEvaluations(courseSubjectId, { term_id: termId, page }),
    )
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (items) => {
          const total = items
            .filter((item) => item.status !== 'cancelled')
            .reduce((sum, item) => sum + Number(item.weight_percentage ?? 0), 0);
          this.termWeightTotal.set(total);
        },
        error: () => this.termWeightTotal.set(null),
      });
  }

  // ── Diálogo directo de creación ─────────────────────────

  protected openCreateDialog(): void {
    this.createError.set(null);
    this.createForm.reset({
      school_year_id: '',
      course_id: '',
      course_subject_id: '',
      teacher_assignment_id: '',
      term_id: '',
      title: '',
      description: '',
      weight_percentage: null,
      auto_publish: false,
    });
    this.createTermOptions.set([]);
    this.createCourseSubjectOptions.set([]);
    this.teacherAssignmentOptions.set([]);
    this.createOpen.set(true);
  }

  protected closeCreateDialog(): void {
    this.createOpen.set(false);
  }

  protected submitCreate(): void {
    if (this.createForm.invalid) {
      this.createForm.markAllAsTouched();
      this.focusFirstInvalid();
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
      auto_publish: raw.auto_publish,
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
          this.syncQueryParams();
          this.reload();
        },
        error: (err) => {
          this.createSubmitting.set(false);
          this.createError.set(
            getApiErrorStatus(err) === 0 ? LAN_ERROR : getApiErrorMessage(err, 'No se pudo crear la evaluación.'),
          );
        },
      });
  }

  private focusFirstInvalid(): void {
    const name = Object.keys(FIELD_IDS).find((field) => this.createForm.get(field)?.invalid);
    if (name) {
      this.document.getElementById(FIELD_IDS[name] ?? '')?.focus();
    }
  }

  private loadCourseOptions(): void {
    fetchAllPages((page) => this.academicCalendar.listSchoolYears({ page }))
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (years) => {
          this.schoolYearOptions.set(years.map((sy) => ({ value: sy.id, label: sy.name })));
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
          if (this.pendingCourseId) {
            this.filterForm.controls.course_id.setValue(this.pendingCourseId, { emitEvent: false });
            if (this.pendingTermId) {
              this.filterForm.controls.term_id.setValue(this.pendingTermId, { emitEvent: false });
            }
            this.loadFilterTerms(this.pendingCourseId);
            this.loadFilterCourseSubjects(this.pendingCourseId, this.pendingSubjectId);
            return;
          }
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

  private loadFilterCourseSubjects(courseId: string, preferredSubjectId = ''): void {
    this.scope
      .courseSubjects(courseId)
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (subjects) => {
          this.courseSubjectRegimes = new Map(subjects.map((cs) => [cs.id, cs.regime]));
          this.courseSubjectOptions.set(
            subjects.map((cs) => ({ value: cs.id, label: cs.label })),
          );
          const preferred = preferredSubjectId
            ? subjects.find((cs) => cs.id === preferredSubjectId)
            : undefined;
          const chosen =
            preferred ?? (this.scope.isTeacher() ? subjects.find((cs) => cs.can_write) : undefined);
          if (chosen) {
            this.filterForm.controls.course_subject_id.setValue(chosen.id, { emitEvent: false });
            this.selectedCourseSubjectId.set(chosen.id);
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
