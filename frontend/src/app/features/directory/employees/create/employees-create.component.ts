import { Location } from '@angular/common';
import { Component, computed, inject, signal } from '@angular/core';
import { takeUntilDestroyed } from '@angular/core/rxjs-interop';
import { AbstractControl, FormControl, FormGroup, ReactiveFormsModule, ValidationErrors, Validators } from '@angular/forms';
import { Router, RouterLink } from '@angular/router';

import { Permission } from '@core/auth/permissions';
import { SessionService } from '@core/session/session.service';
import { getApiErrorMessage } from '@core/errors/api-error';
import { DirectoryService } from '@features/directory/directory.service';
import {
  AccountInput,
  CreateEmployeeFullRequest,
  CreateEmployeeFullResponse,
  DocumentType,
  EmployeeResponse,
  EmployeeType,
  GenderType,
  PersonSearchHit,
} from '@features/directory/directory.types';
import { optionalDocumentPayload } from '@features/directory/utils/optional-document';
import { AlertComponent } from '@shared/alert/alert.component';
import { DateInputComponent } from '@shared/date-input/date-input.component';
import { IconComponent } from '@shared/icon/icon.component';
import { PasswordInputComponent } from '@shared/password-input/password-input.component';
import { PersonLookupComponent } from '@shared/person-lookup/person-lookup.component';
import { SelectComponent, SelectOption } from '@shared/select/select.component';
import { SpinnerComponent } from '@shared/spinner/spinner.component';
import { TextInputComponent } from '@shared/text-input/text-input.component';
import { ToastService } from '@shared/toast/toast.service';

// =============================================================================
// EmployeesCreateComponent — Alta atómica de empleado (Bloque 3)
// =============================================================================
// Vista fluida (/directory/employees/new) con 3 secciones. La cuenta de acceso
// es OPCIONAL y solo se ofrece a quien tiene `UserManage`. Todo se envía en un
// único POST /employees/full: si falla la cuenta, no queda empleado huérfano.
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
  { value: 'unspecified', label: 'Sin especificar' },
];

/** Regla canónica de `users.username`, espejo de `validate_username` en Rust. */
function usernameValidator(control: AbstractControl): ValidationErrors | null {
  const value = String(control.value ?? '').trim().toLowerCase();
  if (value.length < 3 || value.length > 32) return { usernameLength: true };
  if (!/^[a-z][a-z0-9._]*$/.test(value)) return { usernameCharset: true };
  if (value.includes('..') || value.endsWith('.')) return { usernameDots: true };
  return null;
}

function matchPassword(control: AbstractControl): ValidationErrors | null {
  const password = control.parent?.get('password')?.value;
  if (!control.value || !password) return null;
  return password === control.value ? null : { passwordMismatch: true };
}

function suggestUsername(first: string, last: string): string {
  const clean = (value: string): string =>
    value
      .normalize('NFD')
      .replace(/[\u0300-\u036f]/g, '')
      .toLowerCase()
      .replace(/[^a-z0-9]+/g, '.')
      .replace(/^\.+|\.+$/g, '')
      .slice(0, 14);
  const firstPart = clean(first).split('.')[0] ?? '';
  const lastPart = clean(last).split('.')[0] ?? '';
  const candidate = `${firstPart}.${lastPart}`.replace(/\.+/g, '.').replace(/\.$/, '');
  return candidate.length >= 3 ? candidate : '';
}

@Component({
  selector: 'stl-employees-create',
  imports: [
    ReactiveFormsModule,
    RouterLink,
    AlertComponent,
    DateInputComponent,
    IconComponent,
    PasswordInputComponent,
    PersonLookupComponent,
    SelectComponent,
    SpinnerComponent,
    TextInputComponent,
  ],
  templateUrl: './employees-create.component.html',
  styleUrl: './employees-create.component.scss',
})
export class EmployeesCreateComponent {
  private readonly directory = inject(DirectoryService);
  private readonly session = inject(SessionService);
  private readonly toast = inject(ToastService);
  private readonly router = inject(Router);
  private readonly location = inject(Location);

  protected readonly employeeTypes = EMPLOYEE_TYPES;
  protected readonly genderOptions = GENDER_OPTIONS;

  /** RBAC condicional: la ruta solo exige EmployeeManage. */
  protected readonly canCreateAccount = computed(() => this.session.can(Permission.UserManage));
  private readonly employeeType = signal<EmployeeType>('teacher');
  protected readonly isTeacher = computed(() => this.employeeType() === 'teacher');

  protected readonly submitting = signal(false);
  protected readonly errorMessage = signal<string | null>(null);
  protected readonly personId = signal<string | null>(null);
  protected readonly accountEnabled = signal(false);
  protected readonly emailEdited = signal(false);
  protected readonly created = signal<CreateEmployeeFullResponse | null>(null);

  protected readonly personForm = new FormGroup({
    first_names: new FormControl('', { nonNullable: true, validators: [Validators.required] }),
    last_names: new FormControl('', { nonNullable: true, validators: [Validators.required] }),
    document_type: new FormControl<DocumentType>('V', { nonNullable: true }),
    document_number: new FormControl('', { nonNullable: true }),
    birth_date: new FormControl('', { nonNullable: true }),
    gender: new FormControl<GenderType>('unspecified', { nonNullable: true }),
    address: new FormControl('', { nonNullable: true }),
    phone: new FormControl('', { nonNullable: true }),
    email: new FormControl('', { nonNullable: true, validators: [Validators.email] }),
    employee_type: new FormControl<EmployeeType>('teacher', { nonNullable: true }),
    employee_code: new FormControl('', { nonNullable: true }),
    position: new FormControl('', { nonNullable: true }),
    specialty: new FormControl('', { nonNullable: true }),
    hired_on: new FormControl('', { nonNullable: true }),
  });

  protected readonly accountForm = new FormGroup({
    username: new FormControl('', {
      nonNullable: true,
      validators: [Validators.required, usernameValidator],
    }),
    email: new FormControl('', {
      nonNullable: true,
      validators: [Validators.required, Validators.email],
    }),
    password: new FormControl('', {
      nonNullable: true,
      validators: [Validators.required, Validators.minLength(8), Validators.maxLength(128)],
    }),
    confirm: new FormControl('', {
      nonNullable: true,
      validators: [Validators.required, matchPassword],
    }),
  });

  constructor() {
    this.accountForm.controls.password.valueChanges
      .pipe(takeUntilDestroyed())
      .subscribe(() => {
        this.accountForm.controls.confirm.updateValueAndValidity({ emitEvent: false });
      });
    this.personForm.controls.employee_type.valueChanges
      .pipe(takeUntilDestroyed())
      .subscribe((value) => {
        this.employeeType.set(value);
        if (value !== 'teacher') this.personForm.controls.specialty.setValue('');
      });
  }

  /** Reutiliza una persona ya registrada sin duplicarla. */
  protected reusePerson(person: PersonSearchHit): void {
    this.personId.set(person.id);
    this.personForm.patchValue({
      first_names: person.first_names,
      last_names: person.last_names,
      document_type: person.document_type ?? 'V',
      document_number: person.document_number ?? '',
      birth_date: person.birth_date ?? '',
      gender: person.gender,
      address: person.address ?? '',
      phone: person.phone ?? '',
      email: person.email ?? '',
    });
    this.syncAccountDefaults();
  }

  protected editPerson(): void {
    this.personId.set(null);
  }

  protected onPersonalEmailChange(): void {
    this.syncAccountDefaults();
  }

  protected toggleAccount(): void {
    const next = !this.accountEnabled();
    this.accountEnabled.set(next);
    if (next) {
      this.syncAccountDefaults();
    }
  }

  protected submit(): void {
    if (this.submitting() || this.created()) return;
    if (this.personForm.invalid) {
      this.personForm.markAllAsTouched();
      return;
    }
    if (this.accountEnabled() && this.accountForm.invalid) {
      this.accountForm.markAllAsTouched();
      return;
    }

    this.submitting.set(true);
    this.errorMessage.set(null);

    const raw = this.personForm.getRawValue();
    const document = optionalDocumentPayload(raw);
    const account = this.accountEnabled() ? this.accountPayload() : null;
    const request: CreateEmployeeFullRequest = {
      employee: {
        ...(this.personId()
          ? { person_id: this.personId()! }
          : {
              person: {
                first_names: raw.first_names.trim(),
                last_names: raw.last_names.trim(),
                document_type: document.document_type,
                document_number: document.document_number,
                birth_date: raw.birth_date || undefined,
                gender: raw.gender,
                address: raw.address.trim() || undefined,
                phone: raw.phone.trim() || undefined,
                email: raw.email.trim() || undefined,
              },
            }),
        employee_code: raw.employee_code.trim() || undefined,
        employee_type: raw.employee_type,
        position: raw.position.trim() || undefined,
        specialty: raw.employee_type === 'teacher' ? raw.specialty.trim() || undefined : undefined,
        hired_on: raw.hired_on || undefined,
      },
      account,
    };

    this.directory
      .createEmployeeFull(request)
      .subscribe({
        next: (response) => {
          this.submitting.set(false);
          this.created.set(response);
          this.toast.success('Empleado guardado correctamente.');
        },
        error: (err) => {
          this.submitting.set(false);
          this.errorMessage.set(
            getApiErrorMessage(err, 'No se pudo guardar el empleado. Inténtalo de nuevo.'),
          );
        },
      });
  }

  /** CTA posterior al alta de un docente: deep-link con el empleado preseleccionado. */
  protected assignCourses(): void {
    const employee = this.created()?.employee;
    if (!employee) return;
    void this.router.navigate(['/enrollment/teacher-assignments'], {
      queryParams: { employee_id: employee.id },
    });
  }

  protected viewEmployee(): void {
    const employee = this.created()?.employee;
    if (employee) void this.router.navigate(['/directory/employees', employee.id]);
  }

  protected back(): void {
    this.location.back();
  }

  private accountPayload(): AccountInput {
    const raw = this.accountForm.getRawValue();
    return {
      username: raw.username.trim().toLowerCase(),
      email: raw.email.trim(),
      password: raw.password,
    };
  }

  private syncAccountDefaults(): void {
    const employeeType = this.personForm.controls.employee_type.value;
    const username = this.accountForm.controls.username.value.trim();
    if (!username) {
      this.accountForm.controls.username.setValue(
        suggestUsername(
          this.personForm.controls.first_names.value,
          this.personForm.controls.last_names.value,
        ),
      );
    }
    if (!this.emailEdited()) {
      this.accountForm.controls.email.setValue(this.personForm.controls.email.value.trim());
    }
    if (employeeType === 'teacher') {
      this.accountForm.controls.username.markAsPristine();
    }
  }
}
