import { Component, DestroyRef, computed, inject, signal } from '@angular/core';
import { RouterLink, RouterLinkActive } from '@angular/router';
import { FormControl, FormGroup, ReactiveFormsModule, Validators } from '@angular/forms';
import { takeUntilDestroyed } from '@angular/core/rxjs-interop';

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
  DEFAULT_SCOPE_DRAFT,
  draftHasScope,
  composeSubjectCode,
} from '@features/enrollment/utils/subject-scope';
import { SelectComponent, SelectOption } from '@shared/select/select.component';
import { TextInputComponent } from '@shared/text-input/text-input.component';
import { FormDialogComponent } from '@shared/form-dialog/form-dialog.component';

const PAGE_SIZE = 25;

const SPECIALTY_OPTIONS: ReadonlyArray<SelectOption> = [
  { value: 'regular', label: 'Materia regular (Docente de Aula)' },
  { value: 'specialty', label: 'Materia de especialidad' },
];

@Component({
  selector: 'stl-subjects-list',
  imports: [
    RouterLink,
    RouterLinkActive,
    ReactiveFormsModule,
    TextInputComponent,
    SelectComponent,
    FormDialogComponent,
  ],
  templateUrl: './subjects-list.component.html',
  styleUrl: './subjects-list.component.scss',
})
export class SubjectsListComponent {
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
  protected readonly specialtyOptions = SPECIALTY_OPTIONS;

  protected readonly hasMore = computed(() => this.page() < this.totalPages());
  protected readonly isEmpty = computed(() => this.items().length === 0 && !this.loading() && !this.loadError());
  protected readonly hasNoMatches = computed(
    () => this.searchTerm().trim().length > 0 && this.filtered().length === 0,
  );

  /** Filtra client-side por código y nombre de la materia. */
  protected readonly filtered = computed(() => {
    const term = this.searchTerm().trim().toLowerCase();
    if (!term) {
      return this.items();
    }
    return this.items().filter((s) => {
      const code = s.code ?? '';
      const name = s.name ?? '';
      return `${code} ${name} ${s.scope.label}`.toLowerCase().includes(term);
    });
  });

  // ── Estado del modal de creación ────────────────────────────

  protected readonly createOpen = signal(false);
  protected readonly createSubmitting = signal(false);
  protected readonly createError = signal<string | null>(null);
  protected readonly createFormId = 'create-subject-form';

  protected readonly createForm = new FormGroup({
    name: new FormControl('', { nonNullable: true, validators: [Validators.required] }),
    is_specialty: new FormControl('regular', { nonNullable: true }),
    report_card_order: new FormControl<number | null>(null),
    scope: new FormGroup({
      mnemonic: new FormControl(DEFAULT_SCOPE_DRAFT.mnemonic, { nonNullable: true }),
      preschool: new FormControl(DEFAULT_SCOPE_DRAFT.preschool, { nonNullable: true }),
      primary: new FormControl(DEFAULT_SCOPE_DRAFT.primary, { nonNullable: true }),
      highSchool: new FormControl(DEFAULT_SCOPE_DRAFT.highSchool, { nonNullable: true }),
      highSchoolFrom: new FormControl(DEFAULT_SCOPE_DRAFT.highSchoolFrom, {
        nonNullable: true,
        validators: [Validators.min(1), Validators.max(5)],
      }),
      highSchoolTo: new FormControl(DEFAULT_SCOPE_DRAFT.highSchoolTo, {
        nonNullable: true,
        validators: [Validators.min(1), Validators.max(5)],
      }),
    }),
  });

  constructor() {
    this.searchControl.valueChanges
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe((value) => {
        this.searchTerm.set(value);
      });

    this.loadPage(1);
  }

  protected loadPage(page: number): void {
    this.loading.set(true);
    this.loadError.set(null);
    this.enrollment
      .listSubjects({ page, page_size: PAGE_SIZE })
      .pipe(takeUntilDestroyed(this.destroyRef))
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
    this.searchControl.setValue('');
  }

  protected specialtyLabel(s: SubjectResponse): string {
    return s.is_specialty ? 'Especialidad' : 'Materia regular';
  }

  protected scopeLabel(s: SubjectResponse): string {
    return s.scope.label;
  }

  protected mnemonic(s: SubjectResponse): string {
    return (s.code ?? '').split('.')[0] || '—';
  }

  // ── Wizard de creación ──────────────────────────────────────

  protected openCreateDialog(): void {
    this.createError.set(null);
    this.createForm.reset({
      name: '',
      is_specialty: 'regular',
      report_card_order: null,
      scope: { ...DEFAULT_SCOPE_DRAFT },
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
    if (draftHasScope(raw.scope) && !raw.scope.mnemonic.trim()) {
      this.createError.set('Indica un código/mnemónico para la materia con alcance.');
      return;
    }
    this.createSubmitting.set(true);
    this.createError.set(null);
    const input: CreateSubjectInput = {
      name: raw.name.trim(),
      code: composeSubjectCode(raw.scope) || undefined,
      is_specialty: raw.is_specialty === 'specialty',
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
