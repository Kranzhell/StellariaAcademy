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

import { DirectoryService } from '@features/directory/directory.service';
import {
  StudentGuardianResponse,
  StudentResponse,
  UpdateStudentRequest,
} from '@features/directory/directory.types';
import { ConfirmDialogComponent } from '@shared/confirm-dialog/confirm-dialog.component';
import { FormDialogComponent } from '@shared/form-dialog/form-dialog.component';
import { TextInputComponent } from '@shared/text-input/text-input.component';

// =============================================================================
// StudentDetailComponent
// =============================================================================
// Vista de lectura de un estudiante con edición (PATCH), borrado lógico
// y lista de representantes vinculados. El sub-card de representantes
// queda read-only en esta iteración: las acciones link/unlink se montan
// en Bloques F1/F2 sobre esta misma vista.
// =============================================================================

@Component({
  selector: 'stl-student-detail',
  imports: [
    ReactiveFormsModule,
    RouterLink,
    ConfirmDialogComponent,
    FormDialogComponent,
    TextInputComponent,
  ],
  templateUrl: './student-detail.component.html',
  styleUrl: './student-detail.component.scss',
})
export class StudentDetailComponent {
  readonly id = input('');

  protected readonly editFormId = 'edit-student-form';

  private readonly directory = inject(DirectoryService);
  private readonly destroyRef = inject(DestroyRef);
  private readonly router = inject(Router);

  protected readonly student = signal<StudentResponse | null>(null);
  protected readonly links = signal<StudentGuardianResponse[]>([]);
  protected readonly loading = signal(false);

  // ── Estado del modal de edición ───────────────────────────────────────

  protected readonly editOpen = signal(false);
  protected readonly editSubmitting = signal(false);
  protected readonly editError = signal<string | null>(null);

  protected readonly editForm = new FormGroup({
    student_code: new FormControl('', { nonNullable: true }),
    admission_date: new FormControl('', { nonNullable: true }),
    exit_date: new FormControl('', { nonNullable: true }),
  });

  // ── Estado del modal de confirmación de borrado ───────────────────────

  protected readonly deleteOpen = signal(false);
  protected readonly deleteSubmitting = signal(false);
  protected readonly deleteError = signal<string | null>(null);

  protected readonly fullName = computed(() => {
    const s = this.student();
    return s ? `${s.person.first_names} ${s.person.last_names}` : '';
  });

  protected readonly admissionLabel = computed(() => {
    const d = this.student()?.admission_date;
    if (!d) return null;
    return new Intl.DateTimeFormat('es-VE', {
      day: '2-digit',
      month: 'long',
      year: 'numeric',
    }).format(new Date(d));
  });

  constructor() {
    effect(() => {
      const id = this.id();
      if (id && this.student()?.id !== id) {
        this.load(id);
      }
    });
  }

  // ── Edición ───────────────────────────────────────────────────────────

  protected openEditDialog(): void {
    const s = this.student();
    if (!s) return;
    this.editError.set(null);
    this.editForm.reset({
      student_code: s.student_code ?? '',
      admission_date: s.admission_date ?? '',
      exit_date: s.exit_date ?? '',
    });
    this.editOpen.set(true);
  }

  protected closeEditDialog(): void {
    this.editOpen.set(false);
  }

  protected submitEdit(): void {
    const s = this.student();
    if (!s) return;
    if (this.editForm.invalid) {
      this.editForm.markAllAsTouched();
      return;
    }
    this.editSubmitting.set(true);
    this.editError.set(null);
    const raw = this.editForm.getRawValue();
    const body: UpdateStudentRequest = {
      student_code: raw.student_code.trim() || undefined,
      admission_date: raw.admission_date || undefined,
      exit_date: raw.exit_date || undefined,
    };
    this.directory
      .updateStudent(s.id, body)
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (updated) => {
          this.student.set(updated);
          this.editSubmitting.set(false);
          this.editOpen.set(false);
        },
        error: (err) => {
          this.editSubmitting.set(false);
          this.editError.set(err?.error?.message ?? 'No se pudieron guardar los cambios.');
        },
      });
  }

  // ── Borrado lógico ────────────────────────────────────────────────────

  protected openDeleteDialog(): void {
    this.deleteError.set(null);
    this.deleteOpen.set(true);
  }

  protected closeDeleteDialog(): void {
    this.deleteOpen.set(false);
  }

  protected confirmDelete(): void {
    const s = this.student();
    if (!s) return;
    this.deleteSubmitting.set(true);
    this.deleteError.set(null);
    this.directory
      .softDeleteStudent(s.id)
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: () => {
          this.deleteSubmitting.set(false);
          this.deleteOpen.set(false);
          this.router.navigate(['/directory/students']);
        },
        error: (err) => {
          this.deleteSubmitting.set(false);
          this.deleteError.set(err?.error?.message ?? 'No se pudo eliminar el estudiante.');
        },
      });
  }

  // ── Carga ─────────────────────────────────────────────────────────────

  private load(id: string): void {
    this.loading.set(true);
    this.directory
      .getStudent(id)
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (s) => {
          this.student.set(s);
          this.loading.set(false);
          this.loadLinks(id);
        },
        error: () => {
          this.loading.set(false);
        },
      });
  }

  private loadLinks(id: string): void {
    this.directory
      .listStudentGuardians(id)
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (page) => this.links.set(page.items),
      });
  }
}
