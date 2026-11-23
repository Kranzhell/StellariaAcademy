import { Component, DestroyRef, computed, inject, signal } from '@angular/core';
import { ActivatedRoute, Router, RouterLink } from '@angular/router';
import { FormControl, FormGroup, ReactiveFormsModule, Validators } from '@angular/forms';
import { takeUntilDestroyed } from '@angular/core/rxjs-interop';

import { getApiErrorMessage, getApiErrorStatus } from '@core/errors/api-error';
import { Permission } from '@core/auth/permissions';
import { SessionService } from '@core/session/session.service';
import { personDisplayName } from '@core/utils/person-name';
import { GradingService } from '@features/grading/grading.service';
import { GradingScopeService } from '@features/grading/grading-scope.service';
import { AnnualResultResponse } from '@features/grading/grading.types';
import {
  annualStatusLabel,
  annualStatusTone,
  formatDateTime,
} from '@features/grading/utils/grading-presentation';
import { ConfirmDialogComponent } from '@shared/confirm-dialog/confirm-dialog.component';
import { SelectComponent, SelectOption } from '@shared/select/select.component';
import { TextInputComponent } from '@shared/text-input/text-input.component';
import { IconComponent } from '@shared/icon/icon.component';

const PAGE_SIZE = 20;

/** Un `status === 0` significa LAN caída: el mensaje debe decir qué hacer. */
const LAN_ERROR =
  'No se pudo conectar con el servidor del colegio. Revisa la red local e inténtalo de nuevo (LAN).';

@Component({
  selector: 'stl-annual-results-list',
  imports: [RouterLink, ReactiveFormsModule, TextInputComponent, SelectComponent, ConfirmDialogComponent, IconComponent],
  templateUrl: './annual-results-list.component.html',
  styleUrl: './annual-results-list.component.scss',
})
export class AnnualResultsListComponent {
  private readonly grading = inject(GradingService);
  private readonly scope = inject(GradingScopeService);
  private readonly destroyRef = inject(DestroyRef);
  private readonly session = inject(SessionService);
  private readonly route = inject(ActivatedRoute);
  private readonly router = inject(Router);

  protected readonly canManage = computed(() =>
    this.session.can(Permission.AnnualResultManage),
  );

  /** Contexto restaurado desde la URL (deep-link). */
  private readonly pendingCourseId: string;
  private readonly pendingSubjectId: string;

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
      return `Ya hay ${existing} resultado(s) anual(es). Al cerrar el año se recalcularán los definitivos de Preescolar y Primaria. ¿Deseas continuar?`;
    }
    return 'Se consolidarán los 3 lapsos de la materia en la definitiva anual de cada estudiante. ¿Deseas continuar?';
  });

  protected readonly filterForm = new FormGroup({
    course_id: new FormControl('', { nonNullable: true, validators: [Validators.required] }),
    course_subject_id: new FormControl('', { nonNullable: true, validators: [Validators.required] }),
  });

  constructor() {
    const params = this.route.snapshot.queryParamMap;
    this.pendingCourseId = params.get('course_id') ?? '';
    this.pendingSubjectId = params.get('course_subject_id') ?? '';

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
        this.syncQueryParams();
      });

    this.filterForm.controls.course_subject_id.valueChanges
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe((courseSubjectId) => {
        this.selectedCourseSubjectId.set(courseSubjectId);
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
          this.loadError.set(
            getApiErrorStatus(err) === 0
              ? LAN_ERROR
              : getApiErrorMessage(err, 'No se pudieron cargar los resultados anuales.'),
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

  /** Solo se opera Preescolar y Primaria: la definitiva es el literal A–E. */
  protected finalLabel(result: AnnualResultResponse): string {
    return result.final_letter ?? '—';
  }

  protected closedAtLabel(result: AnnualResultResponse): string {
    return formatDateTime(result.closed_at);
  }

  // ── Cierre anual ─────────────────────────────────────────────────────────

  protected canCalculate(): boolean {
    return this.selectedCourseSubjectId() !== '';
  }

  /** Razón visible cuando el CTA de cierre anual está deshabilitado. */
  protected readonly calculateDisabledReason = computed(() => {
    if (this.viaHomeroomView()) {
      return 'Solo lectura: eres docente-guía de la sección, no impartes esta materia.';
    }
    if (!this.canManage()) {
      return 'Solo Dirección o Coordinación pueden cerrar el año.';
    }
    if (!this.selectedCourseSubjectId()) {
      return 'Selecciona una materia para consolidar su definitiva anual.';
    }
    return '';
  });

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
          this.confirmError.set(
            getApiErrorStatus(err) === 0
              ? LAN_ERROR
              : getApiErrorMessage(err, 'No se pudo cerrar el año.'),
          );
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
          if (this.pendingCourseId) {
            this.filterForm.controls.course_id.setValue(this.pendingCourseId, { emitEvent: false });
            this.loadCourseSubjects(this.pendingCourseId, this.pendingSubjectId);
            return;
          }
          if (this.scope.isTeacher() && courses.length === 1) {
            this.filterForm.controls.course_id.setValue(courses[0].id, { emitEvent: false });
            this.loadCourseSubjects(courses[0].id);
          }
        },
      });
  }

  private loadCourseSubjects(courseId: string, preferredSubjectId = ''): void {
    this.scope
      .courseSubjects(courseId)
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (subjects) => {
          this.courseSubjectOptions.set(subjects.map((cs) => ({ value: cs.id, label: cs.label })));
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
}
