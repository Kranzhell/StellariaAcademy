import {
  Component,
  DestroyRef,
  computed,
  effect,
  inject,
  input,
  signal,
} from '@angular/core';
import { Router, RouterLink } from '@angular/router';
import { FormControl, FormGroup, ReactiveFormsModule, Validators } from '@angular/forms';
import { takeUntilDestroyed } from '@angular/core/rxjs-interop';

import { getApiErrorStatus, getApiErrorMessage } from '@core/errors/api-error';
import { parseLocalDate } from '@core/utils/local-date';
import { Permission } from '@core/auth/permissions';
import { SessionService } from '@core/session/session.service';
import { DirectoryService } from '@features/directory/directory.service';
import {
  EmployeeResponse,
  EmployeeType,
  UpdateEmployeeRequest,
} from '@features/directory/directory.types';
import { personInitials, personAvatarTone } from '@features/directory/utils/person-presentation';
import { ConfirmDialogComponent } from '@shared/confirm-dialog/confirm-dialog.component';
import { ToastService } from '@shared/toast/toast.service';
import { DateInputComponent } from '@shared/date-input/date-input.component';
import { FormDialogComponent } from '@shared/form-dialog/form-dialog.component';
import { SelectComponent, SelectOption } from '@shared/select/select.component';
import { TextInputComponent } from '@shared/text-input/text-input.component';

// =============================================================================
// EmployeeDetailComponent
// =============================================================================
// Vista de lectura de un empleado con edición (PATCH) y borrado
// lógico. Renderiza la persona anidada como sub-card. `employee_type`
// es inmutable desde la UI (cambiar el tipo de un empleado activo es
// un workflow administrativo, no un edit de campos libres).
// =============================================================================

const EMPLOYEE_TYPE_LABEL: Record<string, string> = {
  teacher: 'Docente',
  administrative: 'Administrativo',
  director: 'Director',
  coordinator: 'Coordinador',
};

const EMPLOYEE_TYPE_OPTIONS: readonly SelectOption[] = [
  { value: 'teacher', label: 'Docente' },
  { value: 'administrative', label: 'Administrativo' },
  { value: 'director', label: 'Director' },
  { value: 'coordinator', label: 'Coordinador' },
];

const DOCUMENT_TYPE_LABELS = new Map([
  ['V', 'Venezolano'],
  ['E', 'Extranjero'],
  ['P', 'Pasaporte'],
]);

@Component({
  selector: 'stl-employee-detail',
  imports: [
    ReactiveFormsModule,
    RouterLink,
    ConfirmDialogComponent,
    DateInputComponent,
    FormDialogComponent,
    SelectComponent,
    TextInputComponent,
  ],
  templateUrl: './employee-detail.component.html',
  styleUrl: './employee-detail.component.scss',
})
export class EmployeeDetailComponent {
  readonly id = input('');

  protected readonly employeeTypeOptions = EMPLOYEE_TYPE_OPTIONS;
  protected readonly editFormId = 'edit-employee-form';

  private readonly directory = inject(DirectoryService);
  private readonly destroyRef = inject(DestroyRef);
  private readonly session = inject(SessionService);

  protected readonly canManage = computed(() => this.session.can(Permission.EmployeeManage));
  private readonly toast = inject(ToastService);
  private readonly router = inject(Router);

  protected readonly employee = signal<EmployeeResponse | null>(null);
  protected readonly loading = signal(false);
  protected readonly notFound = signal(false);
  protected readonly loadError = signal<string | null>(null);

  // ── Estado del modal de edición ──────────────────

  protected readonly editOpen = signal(false);
  protected readonly editSubmitting = signal(false);
  protected readonly editError = signal<string | null>(null);

  // ── Confirmación de cambio de tipo (altera el rol de acceso) ─────────────

  protected readonly typeChangeOpen = signal(false);
  protected readonly typeChangeSubmitting = signal(false);
  protected readonly typeChangeError = signal<string | null>(null);
  private readonly pendingEdit = signal<UpdateEmployeeRequest | null>(null);

  protected readonly editForm = new FormGroup({
    employee_code: new FormControl('', { nonNullable: true }),
    employee_type: new FormControl('teacher', { nonNullable: true, validators: [Validators.required] }),
    position: new FormControl('', { nonNullable: true }),
    specialty: new FormControl('', { nonNullable: true }),
    hired_on: new FormControl('', { nonNullable: true }),
    ended_on: new FormControl('', { nonNullable: true }),
  });

  // ── Estado del modal de confirmación de borrado ──────

  protected readonly deleteOpen = signal(false);
  protected readonly deleteSubmitting = signal(false);
  protected readonly deleteError = signal<string | null>(null);

  protected readonly fullName = computed(() => {
    const e = this.employee();
    if (!e) return '';
    return `${e.person.first_names} ${e.person.last_names}`;
  });

  protected readonly initials = computed(() => {
    const e = this.employee();
    return e ? personInitials(e.person.first_names, e.person.last_names) : '?';
  });

  protected readonly avatarTone = computed(() => {
    const e = this.employee();
    return e ? personAvatarTone(e.person.first_names, e.person.last_names) : 'bg-brand-300 text-brand-700';
  });

  protected readonly employeeTypeLabel = computed(() => {
    const t = this.employee()?.employee_type;
    return t ? EMPLOYEE_TYPE_LABEL[t] ?? t : '';
  });

  protected readonly documentLabel = computed(() => {
    const e = this.employee();
    if (!e || !e.person.document_type || !e.person.document_number) return null;
    const typeLabel = DOCUMENT_TYPE_LABELS.get(e.person.document_type) ?? e.person.document_type;
    return `${typeLabel} ${e.person.document_number}`;
  });

  protected readonly hiredOnLabel = computed(() => this.formatDate(this.employee()?.hired_on ?? null));
  protected readonly endedOnLabel = computed(() => this.formatDate(this.employee()?.ended_on ?? null));

  constructor() {
    effect(() => {
      const id = this.id();
      if (id && this.employee()?.id !== id) {
        this.load(id);
      }
    });
  }

  // ── Edición ──────────────────────────────────────

  protected openEditDialog(): void {
    const e = this.employee();
    if (!e) return;
    this.editError.set(null);
    this.editForm.reset({
      employee_code: e.employee_code ?? '',
      employee_type: e.employee_type,
      position: e.position ?? '',
      specialty: e.specialty ?? '',
      hired_on: e.hired_on ?? '',
      ended_on: e.ended_on ?? '',
    });
    this.editOpen.set(true);
  }

  protected closeEditDialog(): void {
    this.editOpen.set(false);
  }

  protected submitEdit(): void {
    const e = this.employee();
    if (!e) return;
    if (this.editForm.invalid) {
      this.editForm.markAllAsTouched();
      return;
    }
    const body = this.buildUpdatePayload();
    if (body.employee_type && body.employee_type !== e.employee_type) {
      // Cambiar el tipo altera el rol RBAC del próximo login: confirmar.
      this.pendingEdit.set(body);
      this.typeChangeError.set(null);
      this.typeChangeOpen.set(true);
      return;
    }
    this.sendUpdate(body);
  }

  protected confirmTypeChange(): void {
    const body = this.pendingEdit();
    if (!body) return;
    this.sendUpdate(body, true);
  }

  protected cancelTypeChange(): void {
    if (this.typeChangeSubmitting()) return;
    this.typeChangeOpen.set(false);
    this.typeChangeError.set(null);
    this.pendingEdit.set(null);
  }

  protected onTypeChangeOpenChange(open: boolean): void {
    if (!open) {
      this.cancelTypeChange();
    }
  }

  private buildUpdatePayload(): UpdateEmployeeRequest {
    const raw = this.editForm.getRawValue();
    return {
      employee_code: raw.employee_code.trim() || undefined,
      employee_type: raw.employee_type as EmployeeType,
      position: raw.position.trim() || undefined,
      specialty: raw.specialty.trim() || undefined,
      hired_on: raw.hired_on || undefined,
      ended_on: raw.ended_on || null,
    };
  }

  private sendUpdate(body: UpdateEmployeeRequest, fromTypeChange = false): void {
    const e = this.employee();
    if (!e) return;
    if (fromTypeChange) {
      this.typeChangeSubmitting.set(true);
      this.typeChangeError.set(null);
    } else {
      this.editSubmitting.set(true);
      this.editError.set(null);
    }
    this.directory
      .updateEmployee(e.id, body)
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (updated) => {
          this.employee.set(updated);
          this.editSubmitting.set(false);
          this.typeChangeSubmitting.set(false);
          this.editOpen.set(false);
          this.typeChangeOpen.set(false);
          this.pendingEdit.set(null);
          this.toast.success(
            fromTypeChange
              ? 'Tipo de empleado actualizado. El nuevo rol aplicará en su próximo inicio de sesión.'
              : 'Empleado actualizado.',
          );
        },
        error: (err) => {
          const message = getApiErrorMessage(err, 'No se pudieron guardar los cambios.');
          if (fromTypeChange) {
            this.typeChangeSubmitting.set(false);
            this.typeChangeError.set(message);
          } else {
            this.editSubmitting.set(false);
            this.editError.set(message);
          }
        },
      });
  }

  // ── Borrado lógico ──────────────────────────────────

  protected openDeleteDialog(): void {
    this.deleteError.set(null);
    this.deleteOpen.set(true);
  }

  protected closeDeleteDialog(): void {
    this.deleteOpen.set(false);
  }

  protected confirmDelete(): void {
    const e = this.employee();
    if (!e) return;
    this.deleteSubmitting.set(true);
    this.deleteError.set(null);
    this.directory
      .softDeleteEmployee(e.id)
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: () => {
          this.deleteSubmitting.set(false);
          this.deleteOpen.set(false);
          this.toast.success('Empleado eliminado.');
          this.router.navigate(['/directory/employees']);
        },
        error: (err) => {
          this.deleteSubmitting.set(false);
          this.deleteError.set(getApiErrorMessage(err, 'No se pudo eliminar el empleado.'));
        },
      });
  }

  // ── Carga ──────────────────────────────────────────

  private load(id: string): void {
    this.loading.set(true);
    this.loadError.set(null);
    this.directory
      .getEmployee(id)
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (e) => {
          this.employee.set(e);
          this.loading.set(false);
        },
        error: (err) => {
          if (getApiErrorStatus(err) === 404) {
            this.notFound.set(true);
          } else {
            this.loadError.set(getApiErrorMessage(err, 'No se pudo cargar el empleado.'));
          }
          this.loading.set(false);
        },
      });
  }
  protected retryLoad(): void {
    this.loadError.set(null);
    this.notFound.set(false);
    this.load(this.id());
  }


  private formatDate(iso: string | null): string | null {
    if (!iso) return null;
    return new Intl.DateTimeFormat('es-VE', {
      day: '2-digit',
      month: 'long',
      year: 'numeric',
    }).format(parseLocalDate(iso));
  }
}