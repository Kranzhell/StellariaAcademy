import { Component, DestroyRef, computed, inject, signal } from '@angular/core';
import { RouterLink } from '@angular/router';
import { FormControl, FormGroup, ReactiveFormsModule, Validators } from '@angular/forms';
import { takeUntilDestroyed } from '@angular/core/rxjs-interop';

import { getApiErrorMessage } from '@core/errors/api-error';
import { Permission } from '@core/auth/permissions';
import { SessionService } from '@core/session/session.service';
import { personDisplayName } from '@core/utils/person-name';
import { GradingService } from '@features/grading/grading.service';
import { GradingScopeService } from '@features/grading/grading-scope.service';
import { AnnualResultResponse } from '@features/grading/grading.types';
import {
  annualStatusLabel,
  annualStatusTone,
  formatDate,
  formatDateTime,
} from '@features/grading/utils/grading-presentation';
import { ConfirmDialogComponent } from '@shared/confirm-dialog/confirm-dialog.component';
import { SelectComponent, SelectOption } from '@shared/select/select.component';
import { TextInputComponent } from '@shared/text-input/text-input.component';

const PAGE_SIZE = 20;

@Component({
  selector: 'stl-annual-results-list',
  imports: [RouterLink, ReactiveFormsModule, TextInputComponent, SelectComponent, ConfirmDialogComponent],
  templateUrl: './annual-results-list.component.html',
  styleUrl: './annual-results-list.component.scss',
})
export class AnnualResultsListComponent {
  private readonly grading = inject(GradingService);
  private readonly scope = inject(GradingScopeService);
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
      `${this.studentLabel(result)} ${result.student?.student_code ?? ''}`
        .toLowerCase()
        .includes(term),
    );
  });
  protected readonly hasNoMatches = computed(
    () => this.searchTerm().trim().length > 0 && this.filtered().length === 0,
  );

  // ── Selectores ───────────────────────────────────────────────────────────

  protected readonly courseOptions = signal<SelectOption[]>([]);
  protected readonly courseSubjectOptions = signal<SelectOption[]>([]);

  protected readonly calculateSubmitting = signal(false);
  protected readonly calculateMessage = signal<string | null>(null);
  protected readonly calculateError = signal<string | null>(null);

  protected readonly confirmOpen = signal(false);
  protected readonly confirmError = signal<string | null>(null);
  protected readonly existingResults = computed(() => this.items().length);
  protected readonly confirmMessage = computed(() => {
    const existing = this.existingResults();
    if (existing > 0) {
      return `Ya hay ${existing} resultado(s) anual(es). Al cerrar el año se recalcularán y las reparaciones registradas se descartarán. ¿Deseas continuar?`;
    }
    return 'Se consolidarán los 3 lapsos de la materia en la definitiva anual de cada estudiante. ¿Deseas continuar?';
  });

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
        this.resetList();
        if (courseId) {
          this.loadCourseSubjects(courseId);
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

  protected studentLabel(result: AnnualResultResponse): string {
    return personDisplayName(result.student?.first_names, result.student?.last_names);
  }

  protected studentCode(result: AnnualResultResponse): string {
    return result.student?.student_code ?? '';
  }

  protected subjectLabel(result: AnnualResultResponse): string {
    return result.subject_name ?? '';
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

  /** Fecha real del cierre anual; nunca la de reparación. */
  protected closedAtLabel(result: AnnualResultResponse): string {
    return formatDateTime(result.closed_at);
  }

  protected remediationDateLabel(result: AnnualResultResponse): string {
    return formatDate(result.remediation_date);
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
    this.calculateError.set(null);
    this.calculateMessage.set(null);
    this.confirmError.set(null);
    this.confirmOpen.set(true);
  }

  protected confirmCalculate(): void {
    const courseSubjectId = this.selectedCourseSubjectId();
    if (!courseSubjectId) {
      this.confirmOpen.set(false);
      return;
    }
    this.calculateSubmitting.set(true);
    this.confirmError.set(null);
    this.grading
      .calculateAnnualResults(courseSubjectId)
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (summary) => {
          this.calculateSubmitting.set(false);
          this.confirmOpen.set(false);
          this.calculateMessage.set(
            `Cierre anual completado: ${summary.calculated} estudiante(s); ${summary.skipped} omitido(s) por lapsos incompletos o sin calificaciones válidas.`,
          );
          this.loadPage(1);
        },
        error: (err) => {
          this.calculateSubmitting.set(false);
          this.confirmError.set(getApiErrorMessage(err, 'No se pudo cerrar el año.'));
        },
      });
  }

  protected closeCalculateConfirm(): void {
    this.confirmOpen.set(false);
  }

  // ── Carga de dependencias ────────────────────────────────────────────────

  private loadCourseOptions(): void {
    this.scope
      .courseOptions()
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (courses) => {
          this.courseOptions.set(courses.map((course) => ({ value: course.id, label: course.label })));
          if (this.scope.isTeacher() && courses.length === 1) {
            this.filterForm.controls.course_id.setValue(courses[0].id, { emitEvent: false });
            this.loadCourseSubjects(courses[0].id);
          }
        },
      });
  }

  private loadCourseSubjects(courseId: string): void {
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
}
