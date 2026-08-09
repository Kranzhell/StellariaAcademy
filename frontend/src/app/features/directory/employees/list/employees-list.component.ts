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
import { FormDialogComponent } from '@shared/form-dialog/form-dialog.component';
import { TextInputComponent } from '@shared/text-input/text-input.component';
import { SelectComponent, SelectOption } from '@shared/select/select.component';

// =============================================================================
// EmployeesListComponent
// =============================================================================
// Listado paginado de empleados con filtro por tipo, busqueda client-side,
// carga incremental y modal de creacion. El modal reutiliza
// <stl-form-dialog> + <stl-text-input> + <stl-select>; crea la persona
// inline junto con el empleado en una sola peticion POST (contrato
// CreateEmployeeRequest acepta `person` para alta combinada).
// =============================================================================

@Component({
  selector: 'stl-employees-list',
  imports: [
    ReactiveFormsModule,
    RouterLink,
    FormDialogComponent,
    TextInputComponent,
    SelectComponent,
  ],
  templateUrl: './employees-list.component.html',
  styleUrl: './employees-list.component.scss',
})
export class EmployeesListComponent {
  protected readonly createFormId = 'create-employee-form';

  protected readonly employeeTypes: ReadonlyArray<SelectOption> = [
    { value: 'teacher', label: 'Docente' },
    { value: 'administrative', label: 'Administrativo' },
    { value: 'director', label: 'Director' },
    { value: 'coordinator', label: 'Coordinador' },
  ];
  protected readonly genderOptions: ReadonlyArray<SelectOption> = [
    { value: 'female', label: 'Femenino' },
    { value: 'male', label: 'Masculino' },
    { value: 'other', label: 'Otro' },
  ];
  protected readonly documentTypeOptions: ReadonlyArray<SelectOption> = [
    { value: 'V', label: 'Venezolano (V)' },
    { value: 'E', label: 'Extranjero (E)' },
    { value: 'P', label: 'Pasaporte (P)' },
  ];

  private readonly directory = inject(DirectoryService);
  private readonly destroyRef = inject(DestroyRef);

  protected readonly items = signal<EmployeeResponse[]>([]);
  protected readonly nextCursor = signal<string | null>(null);
  protected readonly loading = signal(false);
  protected readonly employeeType = signal<string | null>(null);
  protected readonly searchTerm = signal('');

  protected readonly hasMore = computed(() => this.nextCursor() !== null);
  protected readonly isEmpty = computed(() => this.items().length === 0 && !this.loading());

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

  // ── Estado del modal de creación ──────────────────────────────────────

  protected readonly createOpen = signal(false);
  protected readonly createSubmitting = signal(false);
  protected readonly createError = signal<string | null>(null);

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
    address: new FormControl('', { nonNullable: true }),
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

  // ── Crear empleado ────────────────────────────────────────────────────

  protected openCreateDialog(): void {
    this.createError.set(null);
    this.createForm.reset({
      first_names: '',
      last_names: '',
      document_type: 'V',
      document_number: '',
      gender: 'female',
      birth_date: '',
      phone: '',
      email: '',
      address: '',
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
        address: raw.address.trim() || undefined,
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
