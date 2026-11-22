import { Component, DestroyRef, computed, inject, signal } from '@angular/core';
import { RouterLink } from '@angular/router';
import { FormControl, FormGroup, ReactiveFormsModule, Validators } from '@angular/forms';
import { takeUntilDestroyed } from '@angular/core/rxjs-interop';
import { Subject, debounceTime, takeUntil } from 'rxjs';

import { getApiErrorMessage } from '@core/errors/api-error';
import { Permission } from '@core/auth/permissions';
import { SessionService } from '@core/session/session.service';
import { EnrollmentService } from '@features/enrollment/enrollment.service';
import {
  CreateSubjectInput,
  Page,
  SubjectResponse,
} from '@features/enrollment/enrollment.types';
import {
  DEFAULT_SUBJECT_STAGES,
  subjectStageLabel,
} from '@features/enrollment/utils/subject-stages';
import { TextInputComponent } from '@shared/text-input/text-input.component';
import { FormDialogComponent } from '@shared/form-dialog/form-dialog.component';
import { IconComponent } from '@shared/icon/icon.component';
import { SectionTabItem, SectionTabsComponent } from '@shared/section-tabs/section-tabs.component';

const PAGE_SIZE = 25;

@Component({
  selector: 'stl-subjects-list',
  imports: [
    RouterLink,
    ReactiveFormsModule,
    TextInputComponent,
    FormDialogComponent,
    IconComponent,
    SectionTabsComponent,
  ],
  templateUrl: './subjects-list.component.html',
  styleUrl: './subjects-list.component.scss',
})
export class SubjectsListComponent {
  protected readonly sectionTabs: readonly SectionTabItem[] = [
    { label: 'Materias', route: '/enrollment/subjects' },
    { label: 'Cursos', route: '/enrollment/courses' },
    { label: 'Asignaciones', route: '/enrollment/teacher-assignments' },
    { label: 'Matrículas', route: '/enrollment/enrollments' },
  ];

  private readonly enrollment = inject(EnrollmentService);
  private readonly destroyRef = inject(DestroyRef);
  private readonly session = inject(SessionService);

  protected readonly canManage = computed(() => this.session.can(Permission.SubjectManage));

  protected readonly items = signal<SubjectResponse[]>([]);
  protected readonly page = signal(1);
  protected readonly totalPages = signal(1);
  protected readonly loading = signal(false);
  protected readonly loadError = signal<string | null>(null);
  protected readonly searchTerm = signal('');
  protected readonly searchControl = new FormControl('', { nonNullable: true });
  /** Cancela la petición en vuelo cuando cambia la búsqueda. */
  private readonly filterChanged = new Subject<void>();

  protected readonly hasMore = computed(() => this.page() < this.totalPages());
  protected readonly isEmpty = computed(
    () =>
      this.items().length === 0 &&
      !this.loading() &&
      !this.loadError() &&
      this.searchTerm().trim().length === 0,
  );
  protected readonly hasNoMatches = computed(
    () =>
      this.searchTerm().trim().length > 0 && this.items().length === 0 && !this.loading(),
  );

  // ── Estado del modal de creación ────────────────────────────

  protected readonly createOpen = signal(false);
  protected readonly createSubmitting = signal(false);
  protected readonly createError = signal<string | null>(null);
  protected readonly createFormId = 'create-subject-form';

  protected readonly createForm = new FormGroup({
    name: new FormControl('', { nonNullable: true, validators: [Validators.required] }),
    is_specialty: new FormControl(false, { nonNullable: true }),
    report_card_order: new FormControl<number | null>(null),
    scope: new FormGroup({
      applies_to_preschool: new FormControl(DEFAULT_SUBJECT_STAGES.applies_to_preschool, {
        nonNullable: true,
      }),
      applies_to_primary: new FormControl(DEFAULT_SUBJECT_STAGES.applies_to_primary, {
        nonNullable: true,
      }),
    }),
  });

  constructor() {
    this.searchControl.valueChanges
      .pipe(debounceTime(300), takeUntilDestroyed(this.destroyRef))
      .subscribe((value) => {
        this.searchTerm.set(value.trim());
        this.reload();
      });

    this.loadPage(1);
  }

  /** Reinicia la paginación y descarta la primera página en vuelo. */
  private reload(): void {
    this.filterChanged.next();
    this.items.set([]);
    this.page.set(1);
    this.totalPages.set(1);
    this.loadPage(1);
  }

  protected loadPage(page: number): void {
    this.loading.set(true);
    this.loadError.set(null);
    const q = this.searchTerm().trim();
    this.enrollment
      .listSubjects({ page, page_size: PAGE_SIZE, ...(q ? { q } : {}) })
      .pipe(takeUntil(this.filterChanged), takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (result: Page<SubjectResponse>) => {
          this.items.update((current) =>
            page === 1 ? result.items : [...current, ...result.items],
          );
          this.page.set(result.page);
          this.totalPages.set(result.total_pages);
          this.loading.set(false);
        },
        error: (err) => {
          this.loadError.set(getApiErrorMessage(err, 'No se pudieron cargar las materias.'));
          this.loading.set(false);
        },
      });
  }
  protected retryLoad(): void {
    this.loadError.set(null);
    this.loadPage(1);
  }


  protected loadMore(): void {
    if (this.hasMore() && !this.loading()) {
      this.loadPage(this.page() + 1);
    }
  }

  protected clearSearch(): void {
    this.searchControl.setValue('', { emitEvent: false });
    this.searchTerm.set('');
    this.reload();
  }

  protected specialtyLabel(s: SubjectResponse): string {
    return s.is_specialty ? 'Especialidad' : 'Materia regular';
  }

  protected scopeLabel(s: SubjectResponse): string {
    return subjectStageLabel(s);
  }

  protected mnemonic(s: SubjectResponse): string {
    return s.code ?? '—';
  }

  // ── Wizard de creación ──────────────────────────────────────

  protected openCreateDialog(): void {
    this.createError.set(null);
    this.createForm.reset({
      name: '',
      is_specialty: false,
      report_card_order: null,
      scope: { ...DEFAULT_SUBJECT_STAGES },
    });
    this.createOpen.set(true);
  }

  protected closeCreateDialog(): void {
    this.createOpen.set(false);
  }

  protected submitCreate(): void {
    if (this.createForm.invalid) {
      this.createForm.markAllAsTouched();
      return;
    }
    const raw = this.createForm.getRawValue();
    if (!raw.scope.applies_to_preschool && !raw.scope.applies_to_primary) {
      this.createError.set('Selecciona al menos una etapa (Preescolar o Primaria).');
      return;
    }
    this.createSubmitting.set(true);
    this.createError.set(null);
    const input: CreateSubjectInput = {
      name: raw.name.trim(),
      is_specialty: raw.is_specialty,
      applies_to_preschool: raw.scope.applies_to_preschool,
      applies_to_primary: raw.scope.applies_to_primary,
      report_card_order: raw.report_card_order ?? undefined,
    };
    this.enrollment
      .createSubject(input)
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (created) => {
          this.items.update((current) => [created, ...current]);
          this.createSubmitting.set(false);
          this.createOpen.set(false);
        },
        error: (err) => {
          this.createSubmitting.set(false);
          this.createError.set(getApiErrorMessage(err, 'No se pudo crear la materia.'));
        },
      });
  }
}
