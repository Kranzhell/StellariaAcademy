import { Component, DestroyRef, computed, inject, signal } from '@angular/core';
import { RouterLink } from '@angular/router';
import { FormControl, FormGroup, ReactiveFormsModule, Validators } from '@angular/forms';
import { takeUntilDestroyed } from '@angular/core/rxjs-interop';

import { getApiErrorMessage } from '@core/errors/api-error';
import { Permission } from '@core/auth/permissions';
import { SessionService } from '@core/session/session.service';
import { personDisplayName } from '@core/utils/person-name';
import { AcademicCalendarService } from '@features/academic-calendar/academic-calendar.service';
import { EnrollmentService } from '@features/enrollment/enrollment.service';
import { CourseResponse } from '@features/enrollment/enrollment.types';
import { GradingService } from '@features/grading/grading.service';
import { TermResultResponse } from '@features/grading/grading.types';
import {
  formatDateTime,
  formatGrade,
  qualitativeGradeTone,
  quantitativeGradeTone,
} from '@features/grading/utils/grading-presentation';
import { SelectComponent, SelectOption } from '@shared/select/select.component';
import { TextInputComponent } from '@shared/text-input/text-input.component';

const PAGE_SIZE = 20;

@Component({
  selector: 'stl-term-results-list',
  imports: [RouterLink, ReactiveFormsModule, TextInputComponent, SelectComponent],
  templateUrl: './term-results-list.component.html',
  styleUrl: './term-results-list.component.scss',
})
export class TermResultsListComponent {
  private readonly grading = inject(GradingService);
  private readonly academicCalendar = inject(AcademicCalendarService);
  private readonly enrollment = inject(EnrollmentService);
  private readonly destroyRef = inject(DestroyRef);
  private readonly session = inject(SessionService);

  protected readonly canManage = computed(() => this.session.can(Permission.GradeManage));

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
  private coursesById = new Map<string, CourseResponse>();

  protected readonly calculateSubmitting = signal(false);
  protected readonly calculateMessage = signal<string | null>(null);
  protected readonly calculateError = signal<string | null>(null);

  protected readonly filterForm = new FormGroup({
    course_id: new FormControl('', { nonNullable: true, validators: [Validators.required] }),
    course_subject_id: new FormControl('', { nonNullable: true, validators: [Validators.required] }),
    term_id: new FormControl('', { nonNullable: true }),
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
          this.loadError.set(getApiErrorMessage(err, 'No se pudieron cargar los resultados por lapso.'));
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
      return 'bg-brand-300 text-brand-700';
    }
    return 'bg-(--color-surface-sunken) text-(--color-text-muted)';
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

  protected calculate(): void {
    const courseSubjectId = this.filterForm.controls.course_subject_id.value;
    const termId = this.filterForm.controls.term_id.value;
    if (!courseSubjectId || !termId) {
      this.calculateError.set('Selecciona una materia y un lapso para cerrar.');
      return;
    }
    this.calculateSubmitting.set(true);
    this.calculateError.set(null);
    this.calculateMessage.set(null);
    this.grading
      .calculateTermResults(courseSubjectId, termId)
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (summary) => {
          this.calculateSubmitting.set(false);
          this.calculateMessage.set(
            `Lapso cerrado: ${summary.calculated} estudiante(s); ${summary.skipped} sin notas válidas.`,
          );
          this.loadPage(1);
        },
        error: (err) => {
          this.calculateSubmitting.set(false);
          this.calculateError.set(getApiErrorMessage(err, 'No se pudo cerrar el lapso.'));
        },
      });
  }

  // ── Carga de dependencias ─────────────────────────────────────────────────

  private loadCourseOptions(): void {
    this.enrollment
      .listCourses({ page: 1, page_size: 100 })
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (page) => {
          this.coursesById = new Map(page.items.map((course) => [course.id, course]));
          this.courseOptions.set(
            page.items.map((course) => ({
              value: course.id,
              label: `${course.academic_level?.name ?? 'Curso'} — Sección ${course.section}`,
            })),
          );
        },
      });
  }

  private loadFilterCourseSubjects(courseId: string): void {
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

  private loadFilterTerms(courseId: string): void {
    const yearId = this.coursesById.get(courseId)?.school_year_id;
    if (!yearId) return;
    this.academicCalendar
      .listTerms(yearId)
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (terms) => {
          this.termOptions.set([
            { value: '', label: 'Todos los lapsos' },
            ...terms.map((t) => ({ value: t.id, label: t.name ?? `Lapso ${t.term_number}` })),
          ]);
        },
      });
  }
}
