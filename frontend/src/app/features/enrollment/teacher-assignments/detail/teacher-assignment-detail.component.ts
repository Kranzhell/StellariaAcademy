import { Component, computed, DestroyRef, effect, inject, input, signal } from '@angular/core';
import { Router, RouterLink } from '@angular/router';
import {
  FormControl,
  FormGroup,
  ReactiveFormsModule,
  Validators,
} from '@angular/forms';
import { takeUntilDestroyed } from '@angular/core/rxjs-interop';

import { getApiErrorStatus, getApiErrorMessage } from '@core/errors/api-error';
import { Permission } from '@core/auth/permissions';
import { SessionService } from '@core/session/session.service';
import { personDisplayName } from '@core/utils/person-name';
import { EnrollmentService } from '@features/enrollment/enrollment.service';
import {
  TeacherAssignmentResponse,
  TeacherAssignmentRole,
  TeacherAssignmentStatus,
  UpdateTeacherAssignmentInput,
} from '@features/enrollment/enrollment.types';
import {
  courseLabel,
  formatDate,
} from '@features/enrollment/utils/enrollment-presentation';
import { SelectComponent, SelectOption } from '@shared/select/select.component';
import { TextInputComponent } from '@shared/text-input/text-input.component';
import { FormDialogComponent } from '@shared/form-dialog/form-dialog.component';
import { ConfirmDialogComponent } from '@shared/confirm-dialog/confirm-dialog.component';
import { ToastService } from '@shared/toast/toast.service';
import { IconComponent } from '@shared/icon/icon.component';

const ROLE_OPTIONS: ReadonlyArray<SelectOption> = [
  { value: 'primary', label: 'Principal' },
  { value: 'co_teacher', label: 'Co-docente' },
  { value: 'assistant', label: 'Asistente' },
  { value: 'substitute', label: 'Suplente' },
];

const STATUS_OPTIONS: ReadonlyArray<SelectOption> = [
  { value: 'active', label: 'Activa' },
  { value: 'inactive', label: 'Inactiva' },
];

@Component({
  selector: 'stl-teacher-assignment-detail',
  imports: [
    RouterLink,
    ReactiveFormsModule,
    TextInputComponent,
    SelectComponent,
    FormDialogComponent,
    ConfirmDialogComponent,
    IconComponent,
  ],
  templateUrl: './teacher-assignment-detail.component.html',
  styleUrl: './teacher-assignment-detail.component.scss',
})
export class TeacherAssignmentDetailComponent {
  protected readonly id = input('');

  private readonly enrollment = inject(EnrollmentService);
  private readonly router = inject(Router);
  private readonly destroyRef = inject(DestroyRef);
  private readonly session = inject(SessionService);

  protected readonly canManage = computed(() => this.session.can(Permission.TeacherAssignmentManage));
  private readonly toast = inject(ToastService);

  protected readonly assignment = signal<TeacherAssignmentResponse | null>(null);
  protected readonly loading = signal(false);
  protected readonly loadError = signal<string | null>(null);
  protected readonly notFound = signal(false);

  // ── Estado del modal editar ─────────────────────────────

  protected readonly editOpen = signal(false);
  protected readonly editSubmitting = signal(false);
  protected readonly editError = signal<string | null>(null);
  protected readonly editFormId = 'edit-ta-form';
  protected readonly roleOptions = ROLE_OPTIONS;
  protected readonly statusOptions = STATUS_OPTIONS;

  protected readonly editForm = new FormGroup({
    role: new FormControl<TeacherAssignmentRole>('primary', { nonNullable: true }),
    status: new FormControl<TeacherAssignmentStatus>('active', { nonNullable: true }),
    workload_percentage: new FormControl<number | null>(100, { validators: [Validators.min(0), Validators.max(100)] }),
  });

  // ── Estado del confirm delete ──────────────────────────

  protected readonly deleteOpen = signal(false);
  protected readonly deleteSubmitting = signal(false);
  protected readonly deleteError = signal<string | null>(null);

  constructor() {
    effect(() => {
      const id = this.id();
      if (id && this.assignment()?.id !== id) {
        this.load(id);
      }
    });
  }

  protected roleLabel(): string {
    const a = this.assignment();
    if (!a) return '';
    return ({
      primary: 'Principal',
      co_teacher: 'Co-docente',
      assistant: 'Asistente',
      substitute: 'Suplente',
    } as Record<string, string>)[a.role] ?? a.role;
  }

  protected statusLabel(): string {
    const a = this.assignment();
    if (!a) return '';
    return a.status === 'active' ? 'Activa' : 'Inactiva';
  }

  protected validFromLabel(): string {
    return formatDate(this.assignment()?.valid_from ?? null);
  }

  protected validUntilLabel(): string {
    return formatDate(this.assignment()?.valid_until ?? null);
  }

  protected employeeCode(): string {
    return this.assignment()?.employee?.employee_code ?? '—';
  }

  protected teacherName(): string {
    const employee = this.assignment()?.employee;
    return personDisplayName(
      employee?.first_names,
      employee?.last_names,
      employee?.employee_code ?? 'Docente sin nombre',
    );
  }

  protected subjectLabel(): string {
    return this.assignment()?.course_subject?.subject_name ?? '—';
  }

  protected courseLabel(): string {
    return courseLabel(this.assignment()?.course_subject?.course);
  }

  protected employeeTypeLabel(): string {
    const t = this.assignment()?.employee?.employee_type;
    if (!t) return '—';
    return ({
      teacher: 'Docente',
      administrative: 'Administrativo',
      director: 'Director',
      coordinator: 'Coordinador',
    } as Record<string, string>)[t] ?? t;
  }

  protected workloadLabel(): string {
    const w = this.assignment()?.workload_percentage;
    return w ? `${w}%` : '—';
  }

  // ── Editar ────────────────────────────────────────────

  protected openEditDialog(): void {
    const a = this.assignment();
    if (!a) return;
    this.editError.set(null);
    this.editForm.reset({
      role: a.role as TeacherAssignmentRole,
      status: a.status as TeacherAssignmentStatus,
      workload_percentage: Number(a.workload_percentage),
    });
    this.editOpen.set(true);
  }

  protected closeEditDialog(): void {
    this.editOpen.set(false);
  }

  protected submitEdit(): void {
    const a = this.assignment();
    if (!a || this.editForm.invalid) {
      this.editForm.markAllAsTouched();
      return;
    }
    this.editSubmitting.set(true);
    this.editError.set(null);
    const raw = this.editForm.getRawValue();
    const input: UpdateTeacherAssignmentInput = {
      role: raw.role,
      status: raw.status,
      workload_percentage: raw.workload_percentage ?? Number(a.workload_percentage),
    };
    this.enrollment
      .updateTeacherAssignment(a.id, input)
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (updated) => {
          this.assignment.set(updated);
          this.editSubmitting.set(false);
          this.editOpen.set(false);
        },
        error: (err) => {
          this.editSubmitting.set(false);
          this.editError.set(getApiErrorMessage(err, 'No se pudo actualizar la asignación.'));
        },
      });
  }

  // ── Eliminar ──────────────────────────────────────────

  protected openDeleteDialog(): void {
    this.deleteOpen.set(true);
  }

  protected closeDeleteDialog(): void {
    this.deleteOpen.set(false);
  }

  protected confirmDelete(): void {
    const a = this.assignment();
    if (!a) return;
    this.deleteSubmitting.set(true);
    this.deleteError.set(null);
    this.enrollment
      .deleteTeacherAssignment(a.id)
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: () => {
          this.deleteSubmitting.set(false);
          this.deleteOpen.set(false);
          this.toast.success('Asignación eliminada.');
          this.router.navigate(['/enrollment/teacher-assignments']);
        },
        error: (err) => {
          this.deleteSubmitting.set(false);
          this.deleteError.set(getApiErrorMessage(err, 'No se pudo eliminar la asignación.'));
        },
      });
  }

  private load(id: string): void {
    this.loading.set(true);
    this.loadError.set(null);
    this.notFound.set(false);
    this.enrollment
      .getTeacherAssignment(id)
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (a) => {
          this.assignment.set(a);
          this.loading.set(false);
        },
        error: (err) => {
          if (getApiErrorStatus(err) === 404) {
            this.notFound.set(true);
          } else {
            this.loadError.set(getApiErrorMessage(err, 'No se pudo cargar la asignación.'));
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

}
