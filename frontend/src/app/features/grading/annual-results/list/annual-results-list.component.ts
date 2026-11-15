import { Component, DestroyRef, computed, inject, signal } from '@angular/core';
import { RouterLink } from '@angular/router';
import { FormControl, FormGroup, ReactiveFormsModule, Validators } from '@angular/forms';
import { takeUntilDestroyed } from '@angular/core/rxjs-interop';

import { getApiErrorMessage } from '@core/errors/api-error';
import { Permission } from '@core/auth/permissions';
import { SessionService } from '@core/session/session.service';
import { EnrollmentService } from '@features/enrollment/enrollment.service';
import { GradingService } from '@features/grading/grading.service';
import { AnnualResultResponse } from '@features/grading/grading.types';
import {
  annualStatusLabel,
  annualStatusTone,
  formatDate,
  formatDateTime,
} from '@features/grading/utils/grading-presentation';
import { SelectComponent, SelectOption } from '@shared/select/select.component';
import { TextInputComponent } from '@shared/text-input/text-input.component';

const PAGE_SIZE = 20;

@Component({
  selector: 'stl-annual-results-list',
  imports: [RouterLink, ReactiveFormsModule, TextInputComponent, SelectComponent],
  templateUrl: './annual-results-list.component.html',
  styleUrl: './annual-results-list.component.scss',
})
export class AnnualResultsListComponent {
  private readonly grading = inject(GradingService);
  private readonly enrollment = inject(EnrollmentService);
  private readonly destroyRef = inject(DestroyRef);
  private readonly session = inject(SessionService);

  protected readonly canManage = computed(() => this.session.can(Permission.GradeManage));

  protected readonly items = signal<AnnualResultResponse[]>([]);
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
  protected readonly filtered = computed(() => {
    const term = this.searchTerm().trim().toLowerCase();
    if (!term) {
      return this.items();
    }
    return this.items().filter((result) =>
      (this.enrollmentLabel(result.enrollment_id) ?? '').toLowerCase().includes(term),
    );
  });
  protected readonly hasNoMatches = computed(
    () => this.searchTerm().trim().length > 0 && this.filtered().length === 0,
  );

  // ── Selectores ───────────────────────────────────────────────────────────

  protected readonly courseOptions = signal<SelectOption[]>([]);
  protected readonly courseSubjectOptions = signal<SelectOption[]>([]);
  private enrollmentCodes = new Map<string, string>();

  protected readonly calculateSubmitting = signal(false);
  protected readonly calculateMessage = signal<string | null>(null);
  protected readonly calculateError = signal<string | null>(null);

  protected readonly filterForm = new FormGroup({
    course_id: new FormControl('', { nonNullable: true, validators: [Validators.required] }),
    course_subject_id: new FormControl('', { nonNullable: true, validators: [Validators.required] }),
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
        this.selectedCourseSubjectId.set('');
        this.courseSubjectOptions.set([]);
        this.enrollmentCodes = new Map();
        this.resetList();
        if (courseId) {
          this.loadCourseSubjects(courseId);
          this.loadEnrollmentCodes(courseId);
        }
      });

    this.filterForm.controls.course_subject_id.valueChanges
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe((courseSubjectId) => {
        this.selectedCourseSubjectId.set(courseSubjectId);
        this.reload();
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
    this.grading
      .listAnnualResults(courseSubjectId, { page, page_size: PAGE_SIZE })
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
          this.loadError.set(getApiErrorMessage(err, 'No se pudieron cargar los resultados anuales.'));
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

  protected enrollmentLabel(enrollmentId: string): string {
    return this.enrollmentCodes.get(enrollmentId) ?? enrollmentId;
  }

  protected statusLabel(result: AnnualResultResponse): string {
    return annualStatusLabel(result.status);
  }

  protected statusTone(result: AnnualResultResponse): string {
    return annualStatusTone(result.status);
  }

  protected finalLabel(result: AnnualResultResponse): string {
    if (result.final_grade !== null) {
      return String(result.final_grade);
    }
    return result.final_letter ?? '—';
  }

  protected closedAtLabel(result: AnnualResultResponse): string {
    if (result.remediation_date) {
      return formatDate(result.remediation_date);
    }
    return formatDateTime(result.closed_at);
  }

  // ── Cierre anual ─────────────────────────────────────────────────────────

  protected canCalculate(): boolean {
    return this.selectedCourseSubjectId() !== '';
  }

  protected calculate(): void {
    const courseSubjectId = this.selectedCourseSubjectId();
    if (!courseSubjectId) {
      this.calculateError.set('Selecciona una materia para cerrar el año.');
      return;
    }
    this.calculateSubmitting.set(true);
    this.calculateError.set(null);
    this.calculateMessage.set(null);
    this.grading
      .calculateAnnualResults(courseSubjectId)
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (summary) => {
          this.calculateSubmitting.set(false);
          this.calculateMessage.set(
            `Cierre anual completado: ${summary.calculated} estudiante(s); ${summary.skipped} sin los 3 lapsos completos.`,
          );
          this.loadPage(1);
        },
        error: (err: { error?: { description?: string } }) => {
          this.calculateSubmitting.set(false);
          this.calculateError.set(getApiErrorMessage(err, 'No se pudo cerrar el año.'));
        },
      });
  }

  // ── Carga de dependencias ────────────────────────────────────────────────

  private loadCourseOptions(): void {
    this.enrollment
      .listCourses({ page: 1, page_size: 100 })
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (page) => {
          this.courseOptions.set(
            page.items.map((course) => ({
              value: course.id,
              label: `${course.academic_level?.name ?? 'Curso'} — Sección ${course.section}`,
            })),
          );
        },
      });
  }

  private loadCourseSubjects(courseId: string): void {
    this.enrollment
      .listCourseSubjects(courseId, { page: 1, page_size: 100 })
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (page) => {
          this.courseSubjectOptions.set(
            page.items.map((cs) => ({ value: cs.id, label: cs.subject?.name ?? 'Materia' })),
          );
        },
      });
  }

  private loadEnrollmentCodes(courseId: string): void {
    this.enrollment
      .listEnrollments({ course_id: courseId, page: 1, page_size: 100 })
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (page) => {
          this.enrollmentCodes = new Map(
            page.items.map((row) => [row.id, row.student?.student_code ?? row.id]),
          );
        },
      });
  }
}
