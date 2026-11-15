import { Component, DestroyRef, computed, inject, signal } from '@angular/core';
import { RouterLink } from '@angular/router';
import { FormControl, FormGroup, ReactiveFormsModule, Validators } from '@angular/forms';
import { takeUntilDestroyed } from '@angular/core/rxjs-interop';

import { getApiErrorMessage } from '@core/errors/api-error';
import { Permission } from '@core/auth/permissions';
import { SessionService } from '@core/session/session.service';
import { DirectoryService } from '@features/directory/directory.service';
import {
  GenderType,
  Page,
  PersonInput,
  PersonResponse,
} from '@features/directory/directory.types';
import { documentNumberValidator, optionalDocumentPayload } from '@features/directory/utils/optional-document';
import { personInitials, personAvatarTone } from '@features/directory/utils/person-presentation';
import { DateInputComponent } from '@shared/date-input/date-input.component';
import { TextInputComponent } from '@shared/text-input/text-input.component';
import { SelectComponent, SelectOption } from '@shared/select/select.component';
import { WizardFormDialogComponent } from '@shared/wizard-form-dialog/wizard-form-dialog.component';
import { WizardStep } from '@shared/wizard-steps/wizard-steps.component';

const PAGE_SIZE = 25;

// =============================================================================
// PeopleListComponent
// =============================================================================
// Listado paginado de personas con busqueda client-side, carga incremental
// via cursor (boton "Cargar mas") y wizard de creacion en 3 pasos:
// Identidad / Documento / Contacto. El wizard reutiliza
// <stl-wizard-form-dialog> (Iter 14) que gestiona la nav Atrás/Siguiente/
// Crear; el consumer solo valida el FormGroup por step y emite submit.
// El FormGroup persiste mientras el usuario navega entre steps.
// =============================================================================

const DOCUMENT_TYPE_OPTIONS: readonly SelectOption[] = [
  { value: 'V', label: 'Venezolano (V)' },
  { value: 'E', label: 'Extranjero (E)' },
  { value: 'P', label: 'Pasaporte (P)' },
];

const GENDER_OPTIONS: readonly SelectOption[] = [
  { value: 'female', label: 'Femenino' },
  { value: 'male', label: 'Masculino' },
  { value: 'other', label: 'Otro' },
];

const STEPS: ReadonlyArray<WizardStep> = [
  { id: 'identity', label: 'Identidad' },
  { id: 'document', label: 'Documento' },
  { id: 'contact', label: 'Contacto' },
];

const FIELDS_BY_STEP: ReadonlyArray<ReadonlyArray<string>> = [
  ['first_names', 'last_names', 'gender', 'birth_date'],
  ['document_type', 'document_number'],
  ['phone', 'email', 'address'],
];

@Component({
  selector: 'stl-people-list',
  imports: [
    ReactiveFormsModule,
    RouterLink,
    DateInputComponent,
    TextInputComponent,
    SelectComponent,
    WizardFormDialogComponent,
  ],
  templateUrl: './people-list.component.html',
  styleUrl: './people-list.component.scss',
})
export class PeopleListComponent {
  protected readonly documentTypeOptions = DOCUMENT_TYPE_OPTIONS;
  protected readonly genderOptions = GENDER_OPTIONS;
  protected readonly createFormId = 'create-person-form';
  protected readonly steps = STEPS;

  private readonly directory = inject(DirectoryService);
  private readonly destroyRef = inject(DestroyRef);
  private readonly session = inject(SessionService);

  protected readonly canManage = computed(() => this.session.can(Permission.PersonManage));

  protected readonly items = signal<PersonResponse[]>([]);
  protected readonly page = signal(1);
  protected readonly totalPages = signal(1);
  protected readonly loading = signal(false);
  protected readonly loadError = signal<string | null>(null);
  protected readonly searchTerm = signal('');
  protected readonly searchControl = new FormControl('', { nonNullable: true });

  protected readonly hasMore = computed(() => this.page() < this.totalPages());
  protected readonly isEmpty = computed(() => this.items().length === 0 && !this.loading() && !this.loadError());
  protected readonly hasNoMatches = computed(
    () => this.searchTerm().trim().length > 0 && this.filtered().length === 0,
  );
  protected readonly filtered = computed(() => {
    const term = this.searchTerm().trim().toLowerCase();
    if (!term) {
      return this.items();
    }
    return this.items().filter((p) => {
      const haystack = `${p.first_names} ${p.last_names} ${p.document_number ?? ''}`.toLowerCase();
      return haystack.includes(term);
    });
  });

  // ── Estado del wizard de creación ─────────────────

  protected readonly createOpen = signal(false);
  protected readonly createSubmitting = signal(false);
  protected readonly createError = signal<string | null>(null);
  protected readonly currentStep = signal(0);

  protected readonly createForm = new FormGroup({
    first_names: new FormControl('', { nonNullable: true, validators: [Validators.required] }),
    last_names: new FormControl('', { nonNullable: true, validators: [Validators.required] }),
    document_type: new FormControl('V', { nonNullable: true }),
    document_number: new FormControl('', {
      nonNullable: true,
      validators: [documentNumberValidator()],
    }),
    gender: new FormControl('female', { nonNullable: true }),
    birth_date: new FormControl('', { nonNullable: true }),
    address: new FormControl('', { nonNullable: true }),
    phone: new FormControl('', { nonNullable: true }),
    email: new FormControl('', { nonNullable: true, validators: [Validators.email] }),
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
    this.directory
      .listPeople({ page, page_size: PAGE_SIZE })
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (result: Page<PersonResponse>) => {
          this.items.update((current) =>
            page === 1 ? result.items : [...current, ...result.items],
          );
          this.page.set(result.page);
          this.totalPages.set(result.total_pages);
          this.loading.set(false);
        },
        error: (err) => {
          this.loadError.set(getApiErrorMessage(err, 'No se pudieron cargar las personas.'));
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

  protected initialsOf(person: PersonResponse): string {
    return personInitials(person.first_names, person.last_names);
  }

  protected toneFor(person: PersonResponse): string {
    return personAvatarTone(person.first_names, person.last_names);
  }

  // ── Wizard de creación ──────────────────────────────

  protected openCreateDialog(): void {
    this.createError.set(null);
    this.currentStep.set(0);
    this.createForm.reset({
      first_names: '',
      last_names: '',
      document_type: 'V',
      gender: 'female',
      birth_date: '',
      address: '',
      phone: '',
      email: '',
    });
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
    const document = optionalDocumentPayload(raw);
    const input: PersonInput = {
      first_names: raw.first_names.trim(),
      last_names: raw.last_names.trim(),
      document_type: document.document_type,
      document_number: document.document_number,
      gender: (raw.gender || undefined) as GenderType | undefined,
      birth_date: raw.birth_date || undefined,
      address: raw.address.trim() || undefined,
      phone: raw.phone.trim() || undefined,
      email: raw.email.trim() || undefined,
    };
    this.directory
      .createPerson(input)
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (created) => {
          this.items.update((current) => [created, ...current]);
          this.createSubmitting.set(false);
          this.createOpen.set(false);
        },
        error: (err) => {
          this.createSubmitting.set(false);
          this.createError.set(getApiErrorMessage(err, 'No se pudo crear la persona.'));
        },
      });
  }
}