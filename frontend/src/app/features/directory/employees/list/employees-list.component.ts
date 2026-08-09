import { Component, DestroyRef, computed, inject, signal } from '@angular/core';
import { RouterLink } from '@angular/router';
import { FormControl, FormGroup, ReactiveFormsModule, Validators } from '@angular/forms';
import { takeUntilDestroyed } from '@angular/core/rxjs-interop';

import { DirectoryService } from '@features/directory/directory.service';
import {
  CreateEmployeeRequest,
  EmployeeResponse,
  Page,
} from '@features/directory/directory.types';
import { personInitials, personAvatarTone } from '@features/directory/utils/person-presentation';
import { DateInputComponent } from '@shared/date-input/date-input.component';
import { FormDialogComponent } from '@shared/form-dialog/form-dialog.component';
import { TextInputComponent } from '@shared/text-input/text-input.component';
import { SelectComponent, SelectOption } from '@shared/select/select.component';
import { WizardStepsComponent, WizardStep } from '@shared/wizard-steps/wizard-steps.component';

// =============================================================================
// EmployeesListComponent
// =============================================================================
// Listado paginado de empleados con filtro por tipo, busqueda client-side,
// carga incremental y wizard de creacion en 3 pasos:
// Persona Identidad / Persona Documento y contacto / Empleado. El modal
// reutiliza <stl-form-dialog> + <stl-text-input> + <stl-select> +
// <stl-date-input> + <stl-wizard-steps>; crea la persona inline junto
// con el empleado en una sola peticion POST.
// =============================================================================

const EMPLOYEE_TYPES: ReadonlyArray<SelectOption> = [
  { value: 'teacher', label: 'Docente' },
  { value: 'administrative', label: 'Administrativo' },
  { value: 'director', label: 'Director' },
  { value: 'coordinator', label: 'Coordinador' },
];

const GENDER_OPTIONS: ReadonlyArray<SelectOption> = [
  { value: 'female', label: 'Femenino' },
  { value: 'male', label: 'Masculino' },
  { value: 'other', label: 'Otro' },
];

const DOCUMENT_TYPE_OPTIONS: ReadonlyArray<SelectOption> = [
  { value: 'V', label: 'Venezolano (V)' },
  { value: 'E', label: 'Extranjero (E)' },
  { value: 'P', label: 'Pasaporte (P)' },
];

const EMPLOYEE_TYPE_LABELS = new Map(EMPLOYEE_TYPES.map((t) => [t.value, t.label]));

const STEPS: ReadonlyArray<WizardStep> = [
  { id: 'identity', label: 'Persona · Identidad' },
  { id: 'document', label: 'Persona · Documento y contacto' },
  { id: 'employee', label: 'Empleado' },
];

const FIELDS_BY_STEP: ReadonlyArray<ReadonlyArray<string>> = [
  ['first_names', 'last_names', 'gender', 'birth_date'],
  ['document_type', 'document_number', 'phone', 'email'],
  ['employee_type', 'employee_code', 'position', 'specialty', 'hired_on'],
];

@Component({
  selector: 'stl-employees-list',
  imports: [
    ReactiveFormsModule,
    RouterLink,
    DateInputComponent,
    FormDialogComponent,
    TextInputComponent,
    SelectComponent,
    WizardStepsComponent,
  ],
  templateUrl: './employees-list.component.html',
  styleUrl: './employees-list.component.scss',
})
export class EmployeesListComponent {
  protected readonly createFormId = 'create-employee-form';

  protected readonly employeeTypes = EMPLOYEE_TYPES;
  protected readonly genderOptions = GENDER_OPTIONS;
  protected readonly documentTypeOptions = DOCUMENT_TYPE_OPTIONS;
  protected readonly steps = STEPS;

  private readonly directory = inject(DirectoryService);
  private readonly destroyRef = inject(DestroyRef);

  protected readonly items = signal<EmployeeResponse[]>([]);
  protected readonly nextCursor = signal<string | null>(null);
  protected readonly loading = signal(false);
  protected readonly employeeType = signal<string | null>(null);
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
    return this.items().filter((e) => {
      const haystack = `${e.person.first_names} ${e.person.last_names} ${e.employee_code ?? ''}`.toLowerCase();
      return haystack.includes(term);
    });
  });

  // ── Estado del wizard de creación ─────────────────

  protected readonly createOpen = signal(false);
  protected readonly createSubmitting = signal(false);
  protected readonly createError = signal<string | null>(null);
  protected readonly currentStep = signal(0);

  protected readonly createForm = new FormGroup({
    // Persona (alta inline)
    first_names: new FormControl('', { nonNullable: true, validators: [Validators.required] }),
    last_names: new FormControl('', { nonNullable: true, validators: [Validators.required] }),
    document_type: new FormControl('V', { nonNullable: true }),
    document_number: new FormControl('', { nonNullable: true }),
    gender: new FormControl('female', { nonNullable: true }),
    birth_date: new FormControl('', { nonNullable: true }),
    phone: new FormControl('', { nonNullable: true }),
    email: new FormControl('', { nonNullable: true, validators: [Validators.email] }),
    // Empleado
    employee_type: new FormControl('teacher', { nonNullable: true, validators: [Validators.required] }),
    employee_code: new FormControl('', { nonNullable: true }),
    position: new FormControl('', { nonNullable: true }),
    specialty: new FormControl('', { nonNullable: true }),
    hired_on: new FormControl('', { nonNullable: true }),
  });

  constructor() {
    this.loadPage(null);
  }

  protected selectType(value: string | null): void {
    this.employeeType.set(value);
    this.items.set([]);
    this.nextCursor.set(null);
    this.loadPage(null);
  }

  protected loadPage(cursor: string | null): void {
    this.loading.set(true);
    const params = cursor === null
      ? (this.employeeType() ? { employee_type: this.employeeType()! } : undefined)
      : { cursor, ...(this.employeeType() ? { employee_type: this.employeeType()! } : {}) };
    this.directory
      .listEmployees(params)
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (page: Page<EmployeeResponse>) => {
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

  protected initialsOf(e: EmployeeResponse): string {
    return personInitials(e.person.first_names, e.person.last_names);
  }

  protected toneFor(e: EmployeeResponse): string {
    return personAvatarTone(e.person.first_names, e.person.last_names);
  }

  protected employeeTypeLabel(value: string): string {
    return EMPLOYEE_TYPE_LABELS.get(value) ?? value;
  }

  // ── Wizard de creación ──────────────────────────────

  protected openCreateDialog(): void {
    this.createError.set(null);
    this.currentStep.set(0);
    this.createForm.reset({
      first_names: '',
      last_names: '',
      document_type: 'V',
      document_number: '',
      gender: 'female',
      birth_date: '',
      phone: '',
      email: '',
      employee_type: 'teacher',
      employee_code: '',
      position: '',
      specialty: '',
      hired_on: '',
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
    const request: CreateEmployeeRequest = {
      employee_type: raw.employee_type,
      person: {
        first_names: raw.first_names.trim(),
        last_names: raw.last_names.trim(),
        document_type: raw.document_type || undefined,
        document_number: raw.document_number.trim() || undefined,
        gender: raw.gender || undefined,
        birth_date: raw.birth_date || undefined,
        phone: raw.phone.trim() || undefined,
        email: raw.email.trim() || undefined,
      },
      employee_code: raw.employee_code.trim() || undefined,
      position: raw.position.trim() || undefined,
      specialty: raw.specialty.trim() || undefined,
      hired_on: raw.hired_on || undefined,
    };
    this.directory
      .createEmployee(request)
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (created) => {
          this.items.update((current) => [created, ...current]);
          this.createSubmitting.set(false);
          this.createOpen.set(false);
        },
        error: (err) => {
          this.createSubmitting.set(false);
          this.createError.set(err?.error?.message ?? 'No se pudo crear el empleado.');
        },
      });
  }
}