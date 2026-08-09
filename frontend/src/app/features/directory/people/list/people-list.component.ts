import { Component, DestroyRef, computed, inject, signal } from '@angular/core';
import { RouterLink } from '@angular/router';
import { FormControl, FormGroup, ReactiveFormsModule, Validators } from '@angular/forms';
import { takeUntilDestroyed } from '@angular/core/rxjs-interop';

import { DirectoryService } from '@features/directory/directory.service';
import { Page, PersonInput, PersonResponse } from '@features/directory/directory.types';
import { personInitials, personAvatarTone } from '@features/directory/utils/person-presentation';
import { DateInputComponent } from '@shared/date-input/date-input.component';
import { FormDialogComponent } from '@shared/form-dialog/form-dialog.component';
import { TextInputComponent } from '@shared/text-input/text-input.component';
import { SelectComponent, SelectOption } from '@shared/select/select.component';
import { WizardStepsComponent, WizardStep } from '@shared/wizard-steps/wizard-steps.component';

// =============================================================================
// PeopleListComponent
// =============================================================================
// Listado paginado de personas con busqueda client-side, carga incremental
// via cursor (boton "Cargar mas") y wizard de creacion en 3 pasos:
// Identidad / Documento / Contacto. El wizard comparte el mismo <stl-form-dialog>
// (que proyecta [stlDialogFooter] con la navegacion Atrás/Siguiente/Crear) y
// reusa <stl-text-input> + <stl-select> + <stl-date-input>. El submit se
// delega al <form> nativo y cierra el dialog al recibir 201 Created.
// Cada step valida sus campos antes de avanzar; el form data persiste
// en el FormGroup mientras el usuario navega.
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
    FormDialogComponent,
    TextInputComponent,
    SelectComponent,
    WizardStepsComponent,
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

  protected readonly items = signal<PersonResponse[]>([]);
  protected readonly nextCursor = signal<string | null>(null);
  protected readonly loading = signal(false);
  protected readonly searchTerm = signal('');

  protected readonly hasMore = computed(() => this.nextCursor() !== null);
  protected readonly isEmpty = computed(() => this.items().length === 0 && !this.loading());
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
    document_number: new FormControl('', { nonNullable: true }),
    gender: new FormControl('female', { nonNullable: true }),
    birth_date: new FormControl('', { nonNullable: true }),
    address: new FormControl('', { nonNullable: true }),
    phone: new FormControl('', { nonNullable: true }),
    email: new FormControl('', { nonNullable: true, validators: [Validators.email] }),
  });

  constructor() {
    this.loadPage(null);
  }

  protected loadPage(cursor: string | null): void {
    this.loading.set(true);
    this.directory
      .listPeople(cursor === null ? undefined : { cursor })
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (page: Page<PersonResponse>) => {
          this.items.update((current) => cursor === null ? page.items : [...current, ...page.items]);
          this.nextCursor.set(page.next_cursor);
          this.loading.set(false);
        },
        error: () => {
          this.loading.set(false);
        },
      });
  }

  protected loadMore(): void {
    const cursor = this.nextCursor();
    if (cursor) {
      this.loadPage(cursor);
    }
  }

  protected onSearch(value: string): void {
    this.searchTerm.set(value);
  }

  protected clearSearch(): void {
    this.searchTerm.set('');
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

  protected nextStep(): void {
    const fields = FIELDS_BY_STEP[this.currentStep()] ?? [];
    const allValid = fields.every((name) => this.createForm.get(name)?.valid);
    if (!allValid) {
      fields.forEach((name) => this.createForm.get(name)?.markAsTouched());
      return;
    }
    this.currentStep.update((n) => Math.min(n + 1, this.steps.length - 1));
  }

  protected prevStep(): void {
    this.currentStep.update((n) => Math.max(n - 1, 0));
  }

  protected isLastStep(): boolean {
    return this.currentStep() === this.steps.length - 1;
  }

  protected submitCreate(): void {
    if (this.createForm.invalid) {
      this.createForm.markAllAsTouched();
      return;
    }
    this.createSubmitting.set(true);
    this.createError.set(null);
    const raw = this.createForm.getRawValue();
    const input: PersonInput = {
      first_names: raw.first_names.trim(),
      last_names: raw.last_names.trim(),
      document_type: raw.document_type || undefined,
      document_number: raw.document_number.trim() || undefined,
      gender: raw.gender || undefined,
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
          this.createError.set(err?.error?.message ?? 'No se pudo crear la persona.');
        },
      });
  }
}