import { Component, DestroyRef, computed, inject, signal } from '@angular/core';
import { ActivatedRoute, Router, RouterLink } from '@angular/router';
import { FormControl, FormGroup, ReactiveFormsModule, Validators } from '@angular/forms';
import { takeUntilDestroyed } from '@angular/core/rxjs-interop';

import { getApiErrorMessage, getApiErrorStatus } from '@core/errors/api-error';
import { Permission } from '@core/auth/permissions';
import { SessionService } from '@core/session/session.service';
import { fetchAllPages } from '@core/utils/fetch-all-pages.util';
import { personDisplayName } from '@core/utils/person-name';
import { EnrollmentService } from '@features/enrollment/enrollment.service';
import { GradingService } from '@features/grading/grading.service';
import { GradingScopeService } from '@features/grading/grading-scope.service';
import { TermResultResponse } from '@features/grading/grading.types';
import {
  formatDateTime,
  formatGrade,
  qualitativeGradeTone,
  quantitativeGradeTone,
} from '@features/grading/utils/grading-presentation';
import { FormDialogComponent } from '@shared/form-dialog/form-dialog.component';
import { ConfirmDialogComponent } from '@shared/confirm-dialog/confirm-dialog.component';
import { SelectComponent, SelectOption } from '@shared/select/select.component';
import { TextInputComponent } from '@shared/text-input/text-input.component';
import { IconComponent } from '@shared/icon/icon.component';

const PAGE_SIZE = 20;

/** Un `status === 0` significa LAN caída: el mensaje debe decir qué hacer. */
const LAN_ERROR =
  'No se pudo conectar con el servidor del colegio. Revisa la red local e inténtalo de nuevo (LAN).';

interface DescriptiveRow {
  enrollmentId: string;
  label: string;
  control: FormControl<string>;
}

@Component({
  selector: 'stl-term-results-list',
  imports: [
    RouterLink,
    ReactiveFormsModule,
    TextInputComponent,
    SelectComponent,
    FormDialogComponent,
    ConfirmDialogComponent,
    IconComponent,
  ],
  templateUrl: './term-results-list.component.html',
  styleUrl: './term-results-list.component.scss',
})
export class TermResultsListComponent {
  private readonly grading = inject(GradingService);
  private readonly enrollment = inject(EnrollmentService);
  private readonly scope = inject(GradingScopeService);
  private readonly destroyRef = inject(DestroyRef);
  private readonly session = inject(SessionService);
  private readonly route = inject(ActivatedRoute);
  private readonly router = inject(Router);

  protected readonly canManage = computed(() => this.session.can(Permission.TermResultManage));

  /** Contexto restaurado desde la URL (deep-link). */
  private readonly pendingCourseId: string;
  private readonly pendingSubjectId: string;
  private readonly pendingTermId: string;

  protected readonly items = signal<TermResultResponse[]>([]);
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
    return this.items().filter((r) => {
      const name = r.term?.name ?? '';
      const number = r.term?.term_number != null ? String(r.term.term_number) : '';
      const student = `${this.studentLabel(r)} ${r.student?.student_code ?? ''}`;
      return `${name} ${number} ${student}`.toLowerCase().includes(term);
    });
  });

  // ── Filtro y cierre de lapso ──────────────────────────────────────────────

  protected readonly courseOptions = signal<SelectOption[]>([]);
  protected readonly courseSubjectOptions = signal<SelectOption[]>([]);
  protected readonly termOptions = signal<SelectOption[]>([]);

  protected readonly calculateSubmitting = signal(false);
  protected readonly calculateMessage = signal<string | null>(null);
  protected readonly calculateError = signal<string | null>(null);

  protected readonly selectedRegime = signal('');
  private courseSubjectRegimes = new Map<string, string>();

  protected readonly confirmOpen = signal(false);
  protected readonly confirmError = signal<string | null>(null);
  protected readonly existingResults = computed(() => this.items().length);
  protected readonly confirmMessage = computed(() => {
    const existing = this.existingResults();
    if (existing > 0) {
      return `Ya hay ${existing} resultado(s) calculado(s) para este lapso. Al cerrar se recalcularán y se actualizará la fecha de cierre. ¿Deseas continuar?`;
    }
    return 'Se consolidarán las notas de la materia en el resultado del lapso. ¿Deseas continuar?';
  });

  // ── Cierre descriptivo de Preescolar ─────────────────────────────────────
  protected readonly descriptiveOpen = signal(false);
  protected readonly descriptiveSubmitting = signal(false);
  protected readonly descriptiveError = signal<string | null>(null);
  protected readonly descriptiveRows = signal<DescriptiveRow[]>([]);
  protected readonly descriptiveValid = signal(false);
  protected readonly descriptiveFormId = 'descriptive-term-form';
  protected readonly descriptiveForm = new FormGroup({});

  protected readonly filterForm = new FormGroup({
    course_id: new FormControl('', { nonNullable: true, validators: [Validators.required] }),
    course_subject_id: new FormControl('', { nonNullable: true, validators: [Validators.required] }),
    term_id: new FormControl('', { nonNullable: true }),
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
        this.selectedRegime.set('');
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
      .subscribe((courseSubjecId) => {
        this.selectedCourseSubjectId.set(courseSubjecId);
        this.selectedRegime.set(
          courseSubjecId ? (this.courseSubjectRegimes.get(courseSubjecId) ?? '') : '',
        );
        this.syncQueryParams();
        this.reload();
      });
    this.filterForm.controls.term_id.valueChanges
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe(() => {
        this.syncQueryParams();
        this.reload();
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
      .listTermResults(courseSubjectId, { term_id: termId, page, page_size: PAGE_SIZE })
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
            getApiErrorStatus(err) === 0
              ? LAN_ERROR
              : getApiErrorMessage(err, 'No se pudieron cargar los resultados por lapso.'),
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

  protected gradeText(r: TermResultResponse): string {
    const grade = formatGrade(r.quantitative_final, r.qualitative_ebra);
    return grade === '—' && r.descriptive_summary ? 'Descriptivo' : grade;
  }

  protected gradeTone(r: TermResultResponse): string {
    if (r.quantitative_final) {
      return quantitativeGradeTone(r.quantitative_final);
    }
    if (r.qualitative_ebra) {
      return qualitativeGradeTone(r.qualitative_ebra);
    }
    if (r.descriptive_summary) {
      return 'bg-(--stl-info-bg) text-(--stl-info)';
    }
    return 'bg-(--stl-sunken) text-(--stl-ink-muted)';
  }

  protected studentLabel(r: TermResultResponse): string {
    return personDisplayName(r.student?.first_names, r.student?.last_names);
  }

  protected studentCode(r: TermResultResponse): string {
    return r.student?.student_code ?? '';
  }

  protected subjectLabel(r: TermResultResponse): string {
    return r.subject_name ?? '';
  }

  protected calculatedLabel(r: TermResultResponse): string {
    return formatDateTime(r.calculated_at);
  }

  protected termLabel(r: TermResultResponse): string {
    if (!r.term) return 'Sin lapso';
    const name = r.term.name ?? '';
    return name ? `Lapso ${r.term.term_number} · ${name}` : `Lapso ${r.term.term_number}`;
  }

  // ── Cierre de lapso ──────────────────────────────────────────────────────

  protected canCalculate(): boolean {
    return (
      this.filterForm.controls.course_subject_id.value !== '' &&
      this.filterForm.controls.term_id.value !== ''
    );
  }

  /** Razón visible cuando el CTA de consolidación está deshabilitado. */
  protected readonly calculateDisabledReason = computed(() => {
    if (this.viaHomeroomView()) {
      return 'Solo lectura: eres docente-guía de la sección, no impartes esta materia.';
    }
    if (!this.canManage()) {
      return 'Solo Dirección o Coordinación pueden cerrar el lapso.';
    }
    if (!this.filterForm.controls.course_subject_id.value) {
      return 'Selecciona una materia para poder cerrar el lapso.';
    }
    if (!this.filterForm.controls.term_id.value) {
      return 'Selecciona el lapso que deseas cerrar y consolidar.';
    }
    return '';
  });

  protected calculate(): void {
    const courseSubjectId = this.filterForm.controls.course_subject_id.value;
    const termId = this.filterForm.controls.term_id.value;
    if (!courseSubjectId || !termId) {
      this.calculateError.set('Selecciona una materia y un lapso para cerrar.');
      return;
    }
    if (this.selectedRegime() === 'descriptive') {
      this.openDescriptiveDialog();
      return;
    }
    this.calculateError.set(null);
    this.calculateMessage.set(null);
    this.confirmError.set(null);
    this.confirmOpen.set(true);
  }

  protected confirmCalculate(): void {
    const courseSubjectId = this.filterForm.controls.course_subject_id.value;
    const termId = this.filterForm.controls.term_id.value;
    if (!courseSubjectId || !termId) {
      this.confirmOpen.set(false);
      return;
    }
    this.calculateSubmitting.set(true);
    this.confirmError.set(null);
    this.grading
      .calculateTermResults(courseSubjectId, termId)
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (summary) => {
          this.calculateSubmitting.set(false);
          this.confirmOpen.set(false);
          this.calculateMessage.set(
            `Lapso cerrado: ${summary.calculated} estudiante(s); ${summary.skipped} sin notas válidas.`,
          );
          this.loadPage(1);
        },
        error: (err) => {
          this.calculateSubmitting.set(false);
          this.confirmError.set(
            getApiErrorStatus(err) === 0
              ? LAN_ERROR
              : getApiErrorMessage(err, 'No se pudo cerrar el lapso.'),
          );
        },
      });
  }

  protected closeCalculateConfirm(): void {
    this.confirmOpen.set(false);
  }

  // ── Cierre descriptivo de Preescolar ─────────────────────────────────────

  /** Preescolar no envía `{}`: exige el resumen de cada estudiante activo. */
  protected openDescriptiveDialog(): void {
    const courseId = this.filterForm.controls.course_id.value;
    const courseSubjectId = this.filterForm.controls.course_subject_id.value;
    const termId = this.filterForm.controls.term_id.value;
    if (!courseId || !courseSubjectId || !termId) {
      this.calculateError.set('Selecciona una materia y un lapso para cerrar.');
      return;
    }
    this.descriptiveError.set(null);
    this.descriptiveSubmitting.set(false);
    this.descriptiveRows.set([]);
    this.calculateError.set(null);
    this.calculateMessage.set(null);
    fetchAllPages((page) =>
      this.grading.listTermResults(courseSubjectId, { term_id: termId, page }),
    )
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (existing) => {
          const summaries = new Map(
            existing.map((row) => [row.enrollment_id, row.descriptive_summary ?? '']),
          );
          this.loadEnrollmentsForDescriptive(courseId, summaries);
        },
        error: (err) => {
          this.descriptiveError.set(
            getApiErrorStatus(err) === 0
              ? LAN_ERROR
              : getApiErrorMessage(err, 'No se pudieron cargar los resultados del lapso.'),
          );
        },
      });
  }

  private loadEnrollmentsForDescriptive(
    courseId: string,
    summaries: Map<string, string>,
  ): void {
    fetchAllPages((page) => this.enrollment.listEnrollments({ course_id: courseId, page }))
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (enrollments) => {
          const rows: DescriptiveRow[] = enrollments
            .filter((enrollment) => enrollment.status === 'active')
            .map((enrollment) => ({
              enrollmentId: enrollment.id,
              label: `${personDisplayName(
                enrollment.student?.first_names,
                enrollment.student?.last_names,
              )} · ${enrollment.student?.student_code ?? 'Sin código'}`,
              control: new FormControl(summaries.get(enrollment.id) ?? '', {
                nonNullable: true,
              }),
            }));
          for (const row of rows) {
            row.control.valueChanges
              .pipe(takeUntilDestroyed(this.destroyRef))
              .subscribe(() => this.refreshDescriptiveValid(rows));
          }
          this.descriptiveRows.set(rows);
          this.refreshDescriptiveValid(rows);
          this.descriptiveOpen.set(true);
        },
        error: (err) => {
          this.descriptiveError.set(
            getApiErrorStatus(err) === 0
              ? LAN_ERROR
              : getApiErrorMessage(err, 'No se pudieron cargar los estudiantes del curso.'),
          );
        },
      });
  }

  protected canSubmitDescriptive(): boolean {
    return this.descriptiveValid();
  }

  private refreshDescriptiveValid(rows: DescriptiveRow[]): void {
    this.descriptiveValid.set(
      rows.length > 0 &&
        rows.every((row) => {
          const value = row.control.value.trim();
          return value.length >= 1 && value.length <= 2000;
        }),
    );
  }

  protected submitDescriptive(): void {
    const courseSubjectId = this.filterForm.controls.course_subject_id.value;
    const termId = this.filterForm.controls.term_id.value;
    if (!courseSubjectId || !termId) return;
    if (!this.canSubmitDescriptive()) {
      this.descriptiveError.set(
        'Escribe el resumen de cada estudiante (de 1 a 2000 caracteres) antes de cerrar.',
      );
      return;
    }
    this.descriptiveSubmitting.set(true);
    this.descriptiveError.set(null);
    this.grading
      .calculateTermResults(courseSubjectId, termId, {
        results: this.descriptiveRows().map((row) => ({
          enrollment_id: row.enrollmentId,
          descriptive_summary: row.control.value.trim(),
        })),
      })
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (summary) => {
          this.descriptiveSubmitting.set(false);
          this.descriptiveOpen.set(false);
          this.calculateMessage.set(
            `Lapso cerrado: ${summary.calculated} estudiante(s); ${summary.skipped} sin resumen.`,
          );
          this.loadPage(1);
        },
        error: (err) => {
          this.descriptiveSubmitting.set(false);
          this.descriptiveError.set(
            getApiErrorStatus(err) === 0
              ? LAN_ERROR
              : getApiErrorMessage(err, 'No se pudo cerrar el lapso.'),
          );
        },
      });
  }

  protected closeDescriptiveDialog(): void {
    this.descriptiveOpen.set(false);
  }

  // ── Carga de dependencias ─────────────────────────────────────────────────

  private loadCourseOptions(): void {
    this.scope
      .courseOptions()
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (courses) => {
          this.courseOptions.set(courses.map((course) => ({ value: course.id, label: course.label })));
          if (this.pendingCourseId) {
            this.filterForm.controls.course_id.setValue(this.pendingCourseId, { emitEvent: false });
            if (this.pendingTermId) {
              this.filterForm.controls.term_id.setValue(this.pendingTermId, { emitEvent: false });
            }
            this.loadFilterTerms(this.pendingCourseId);
            this.loadFilterCourseSubjects(this.pendingCourseId, this.pendingSubjectId);
            return;
          }
          if (this.scope.isTeacher() && courses.length === 1) {
            this.filterForm.controls.course_id.setValue(courses[0].id, { emitEvent: false });
            this.loadFilterCourseSubjects(courses[0].id);
            this.loadFilterTerms(courses[0].id);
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
          this.courseSubjectOptions.set(subjects.map((cs) => ({ value: cs.id, label: cs.label })));
          const preferred = preferredSubjectId
            ? subjects.find((cs) => cs.id === preferredSubjectId)
            : undefined;
          const chosen =
            preferred ?? (this.scope.isTeacher() ? subjects.find((cs) => cs.can_write) : undefined);
          if (chosen) {
            this.filterForm.controls.course_subject_id.setValue(chosen.id, { emitEvent: false });
            this.selectedCourseSubjectId.set(chosen.id);
            this.selectedRegime.set(chosen.regime);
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
}
