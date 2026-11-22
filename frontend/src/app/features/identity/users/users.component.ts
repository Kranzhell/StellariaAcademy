import { Component, DestroyRef, computed, inject, signal } from '@angular/core';
import { FormControl, FormGroup, ReactiveFormsModule, Validators } from '@angular/forms';
import { takeUntilDestroyed } from '@angular/core/rxjs-interop';
import { debounceTime } from 'rxjs';

import { Permission, Role, ROLE_LABELS } from '@core/auth/permissions';
import { getApiErrorCode, getApiErrorMessage, getApiErrorStatus } from '@core/errors/api-error';
import { SessionService } from '@core/session/session.service';
import { fetchAllPages } from '@core/utils/fetch-all-pages.util';
import { DirectoryService } from '@features/directory/directory.service';
import { EmployeeResponse } from '@features/directory/directory.types';
import {
  CreateUserRequest,
  ListUsersParams,
  UserPage,
  UserResponse,
  UserStatus,
} from '@features/identity/identity.types';
import { IdentityService } from '@features/identity/identity.service';
import { FormDialogComponent } from '@shared/form-dialog/form-dialog.component';
import { IconComponent } from '@shared/icon/icon.component';
import { PasswordInputComponent } from '@shared/password-input/password-input.component';
import { SelectComponent, SelectOption } from '@shared/select/select.component';
import { TextInputComponent } from '@shared/text-input/text-input.component';
import { ToastService } from '@shared/toast/toast.service';

const PAGE_SIZE = 25;
/** Tamaño de cada chunk del `fetchAllPages`: no es un tope del catálogo. */
const EMPLOYEE_CHUNK_SIZE = 100;

const STATUS_OPTIONS: readonly SelectOption[] = [
  { value: '', label: 'Todas' },
  { value: 'active', label: 'Activa' },
  { value: 'inactive', label: 'Inactiva' },
  { value: 'blocked', label: 'Bloqueada' },
];

const STATUS_LABEL: Readonly<Record<UserStatus, string>> = {
  active: 'Activa',
  inactive: 'Inactiva',
  blocked: 'Bloqueada',
};

const STATUS_BADGE: Readonly<Record<UserStatus, string>> = {
  active: 'stl-badge--grade-excelente',
  inactive: 'stl-badge--status-draft',
  blocked: 'stl-badge--status-cancelled',
};

/** 409 del alta: textos accionables en español para el usuario del plantel. */
const CREATE_ERROR_MESSAGES: Readonly<Record<string, string>> = {
  employee_already_has_user:
    'Ese empleado ya tiene una cuenta. Restablece su contraseña desde el listado.',
  username_taken: 'Ese nombre de usuario ya está en uso. Elige otro.',
  email_taken: 'Ese correo electrónico ya está registrado. Usa otro.',
};

const LAN_ERROR_MESSAGE =
  'No se pudo conectar con el servidor del plantel. Verifica tu conexión a la red local e inténtalo de nuevo.';

// =============================================================================
// UsersComponent
// =============================================================================
// Administración de cuentas de acceso (Bloque 8). Listado paginado con búsqueda
// y filtro de estado 100 % server-side, tabla densa en escritorio y tarjetas en
// móvil. Las dos altas (usuario y restablecimiento) usan los diálogos
// compartidos y son inmediatas: en la LAN no hay correo de por medio.
// =============================================================================

@Component({
  selector: 'stl-users',
  imports: [
    ReactiveFormsModule,
    FormDialogComponent,
    IconComponent,
    PasswordInputComponent,
    SelectComponent,
    TextInputComponent,
  ],
  templateUrl: './users.component.html',
  styleUrl: './users.component.scss',
})
export class UsersComponent {
  protected readonly createFormId = 'create-user-form';
  protected readonly resetFormId = 'reset-user-password-form';
  protected readonly statusOptions = STATUS_OPTIONS;

  private readonly identity = inject(IdentityService);
  private readonly directory = inject(DirectoryService);
  private readonly session = inject(SessionService);
  private readonly toast = inject(ToastService);
  private readonly destroyRef = inject(DestroyRef);

  protected readonly canManage = computed(() => this.session.can(Permission.UserManage));

  // ── Listado ─────────────────────────────────────────────

  protected readonly items = signal<readonly UserResponse[]>([]);
  protected readonly page = signal(1);
  protected readonly totalPages = signal(1);
  protected readonly totalItems = signal(0);
  protected readonly loading = signal(false);
  protected readonly loadError = signal<string | null>(null);

  protected readonly searchControl = new FormControl('', { nonNullable: true });
  protected readonly statusControl = new FormControl('', { nonNullable: true });
  protected readonly searchTerm = signal('');
  protected readonly status = signal('');

  protected readonly hasFilters = computed(
    () => this.searchTerm().trim().length > 0 || this.status().length > 0,
  );
  protected readonly isEmpty = computed(
    () =>
      this.items().length === 0 &&
      !this.loading() &&
      !this.loadError() &&
      !this.hasFilters(),
  );

  // ── Alta de usuario ─────────────────────────────────────

  protected readonly createOpen = signal(false);
  protected readonly createSubmitting = signal(false);
  protected readonly createError = signal<string | null>(null);

  protected readonly createForm = new FormGroup({
    employee_id: new FormControl('', { nonNullable: true, validators: [Validators.required] }),
    username: new FormControl('', { nonNullable: true, validators: [Validators.required] }),
    email: new FormControl('', {
      nonNullable: true,
      validators: [Validators.required, Validators.email],
    }),
    password: new FormControl('', {
      nonNullable: true,
      validators: [Validators.required, Validators.minLength(8)],
    }),
  });

  protected readonly employeeSearchControl = new FormControl('', { nonNullable: true });
  protected readonly employees = signal<readonly EmployeeResponse[]>([]);
  protected readonly employeesLoading = signal(false);
  protected readonly employeesError = signal<string | null>(null);
  protected readonly selectedEmployee = signal<EmployeeResponse | null>(null);

  // ── Restablecimiento ────────────────────────────────────

  protected readonly resetOpen = signal(false);
  protected readonly resetSubmitting = signal(false);
  protected readonly resetError = signal<string | null>(null);
  protected readonly resetTarget = signal<UserResponse | null>(null);

  protected readonly resetForm = new FormGroup({
    password: new FormControl('', {
      nonNullable: true,
      validators: [Validators.required, Validators.minLength(8)],
    }),
  });

  constructor() {
    this.searchControl.valueChanges
      .pipe(debounceTime(300), takeUntilDestroyed(this.destroyRef))
      .subscribe((value) => {
        this.searchTerm.set(value.trim());
        this.reload();
      });

    this.statusControl.valueChanges
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe((value) => {
        this.status.set(value);
        this.reload();
      });

    this.employeeSearchControl.valueChanges
      .pipe(debounceTime(300), takeUntilDestroyed(this.destroyRef))
      .subscribe(() => this.loadEmployees());

    this.loadPage(1);
  }

  // ── Carga y filtros ─────────────────────────────────────

  protected loadPage(page: number): void {
    this.loading.set(true);
    this.loadError.set(null);

    const params: ListUsersParams = { page, page_size: PAGE_SIZE };
    const q = this.searchTerm().trim();
    const status = this.status();
    if (q) params.q = q;
    if (status) params.status = status as UserStatus;

    this.identity
      .listUsers(params)
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (result: UserPage) => {
          this.items.set(result.items);
          this.page.set(result.page);
          this.totalPages.set(Math.max(result.total_pages, 1));
          this.totalItems.set(result.total_items);
          this.loading.set(false);
        },
        error: (err) => {
          this.loadError.set(getApiErrorMessage(err, 'No se pudieron cargar las cuentas.'));
          this.loading.set(false);
        },
      });
  }

  private reload(): void {
    this.items.set([]);
    this.page.set(1);
    this.totalPages.set(1);
    this.loadPage(1);
  }

  protected goToPage(page: number): void {
    if (page < 1 || page > this.totalPages() || this.loading()) return;
    this.loadPage(page);
  }

  protected retryLoad(): void {
    this.loadError.set(null);
    this.loadPage(this.page());
  }

  protected clearFilters(): void {
    this.searchControl.setValue('', { emitEvent: false });
    this.statusControl.setValue('', { emitEvent: false });
    this.searchTerm.set('');
    this.status.set('');
    this.reload();
  }

  // ── Presentación ────────────────────────────────────────

  protected statusLabel(status: UserStatus): string {
    return STATUS_LABEL[status] ?? status;
  }

  protected statusBadge(status: UserStatus): string {
    return STATUS_BADGE[status] ?? 'stl-badge--status-draft';
  }

  protected roleLabel(role: string | null | undefined): string {
    if (!role) return '—';
    return ROLE_LABELS[role as Role] ?? role;
  }

  protected employeeName(user: UserResponse): string {
    return user.employee_name?.trim() || 'Sin empleado';
  }

  /** DD/MM/YYYY desde la porción de fecha del RFC3339 (determinista en LAN). */
  protected formatCreatedAt(iso: string | null | undefined): string {
    if (!iso) return '—';
    const [y, m, d] = iso.slice(0, 10).split('-');
    if (!y || !m || !d) return iso;
    return `${d}/${m}/${y}`;
  }

  // ── Alta de usuario ─────────────────────────────────────

  protected openCreateDialog(): void {
    this.createError.set(null);
    this.createForm.reset({
      employee_id: '',
      username: '',
      email: '',
      password: '',
    });
    this.selectedEmployee.set(null);
    this.employees.set([]);
    this.employeesError.set(null);
    this.employeeSearchControl.setValue('', { emitEvent: false });
    this.createOpen.set(true);
    this.loadEmployees();
  }

  protected closeCreateDialog(): void {
    this.createOpen.set(false);
  }

  /**
   * Recorre TODAS las páginas del directorio. `page_size` es solo el tamaño
   * de chunk: un catálogo grande no se trunca en 100 empleados.
   */
  protected loadEmployees(): void {
    this.employeesLoading.set(true);
    this.employeesError.set(null);
    const q = this.employeeSearchControl.value.trim();

    fetchAllPages((page: number) =>
      this.directory.listEmployees({
        page,
        page_size: EMPLOYEE_CHUNK_SIZE,
        ...(q ? { q } : {}),
      }),
    )
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (list) => {
          this.employees.set(list);
          this.employeesLoading.set(false);
        },
        error: (err) => {
          this.employeesLoading.set(false);
          this.employeesError.set(
            getApiErrorMessage(err, 'No se pudo cargar el directorio de empleados.'),
          );
        },
      });
  }

  protected selectEmployee(employee: EmployeeResponse): void {
    if (employee.has_user === true) return;
    this.createError.set(null);
    this.selectedEmployee.set(employee);
    this.createForm.patchValue({
      employee_id: employee.id,
      username: this.suggestedUsername(employee),
      email: employee.person.email ?? '',
    });
  }

  protected submitCreate(): void {
    if (this.createSubmitting()) return;
    if (this.createForm.invalid) {
      this.createForm.markAllAsTouched();
      this.createError.set(
        'Selecciona un empleado y completa usuario, correo y contraseña (mínimo 8 caracteres).',
      );
      return;
    }

    const raw = this.createForm.getRawValue();
    const request: CreateUserRequest = {
      employee_id: raw.employee_id,
      username: raw.username.trim(),
      email: raw.email.trim(),
      password: raw.password,
    };

    this.createSubmitting.set(true);
    this.createError.set(null);
    this.identity
      .createUser(request)
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: () => {
          this.createSubmitting.set(false);
          this.createOpen.set(false);
          this.toast.success('Cuenta creada. Ya puede iniciar sesión en la red del plantel.');
          this.reload();
        },
        error: (err) => {
          this.createSubmitting.set(false);
          this.createError.set(
            this.errorMessage(err, 'No se pudo crear la cuenta.', CREATE_ERROR_MESSAGES),
          );
        },
      });
  }

  private suggestedUsername(employee: EmployeeResponse): string {
    return `${employee.person.first_names}.${employee.person.last_names}`
      .normalize('NFD')
      .replace(/[\u0300-\u036f]/g, '')
      .toLowerCase()
      .replace(/[^a-z0-9._]+/g, '.')
      .replace(/\.+/g, '.')
      .replace(/^\.|\.$/g, '')
      .slice(0, 32);
  }

  // ── Restablecer contraseña ──────────────────────────────

  protected openResetDialog(user: UserResponse): void {
    this.resetTarget.set(user);
    this.resetError.set(null);
    this.resetForm.reset({ password: '' });
    this.resetOpen.set(true);
  }

  protected closeResetDialog(): void {
    this.resetOpen.set(false);
  }

  protected submitReset(): void {
    if (this.resetSubmitting()) return;
    const target = this.resetTarget();
    if (!target) return;
    if (this.resetForm.invalid) {
      this.resetForm.markAllAsTouched();
      this.resetError.set('La contraseña debe tener al menos 8 caracteres.');
      return;
    }

    this.resetSubmitting.set(true);
    this.resetError.set(null);
    this.identity
      .resetUserPassword(target.user_id, { password: this.resetForm.controls.password.value })
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: () => {
          this.resetSubmitting.set(false);
          this.resetOpen.set(false);
          this.toast.success('Contraseña restablecida. Aplica de inmediato en la red del plantel.');
        },
        error: (err) => {
          this.resetSubmitting.set(false);
          this.resetError.set(
            this.errorMessage(err, 'No se pudo restablecer la contraseña.'),
          );
        },
      });
  }

  /** status 0 = sin respuesta HTTP: mensaje accionable de red, nunca el texto inglés. */
  private errorMessage(
    err: unknown,
    fallback: string,
    codes: Readonly<Record<string, string>> = {},
  ): string {
    if (getApiErrorStatus(err) === 0) return LAN_ERROR_MESSAGE;
    const code = getApiErrorCode(err);
    return (code ? codes[code] : undefined) ?? getApiErrorMessage(err, fallback);
  }
}
