import { Component, DestroyRef, computed, inject, signal } from '@angular/core';
import { RouterLink } from '@angular/router';
import { FormControl, FormGroup, ReactiveFormsModule, Validators } from '@angular/forms';
import { takeUntilDestroyed } from '@angular/core/rxjs-interop';

import { DirectoryService } from '@features/directory/directory.service';
import {
  CreateStudentRequest,
  Page,
  StudentResponse,
} from '@features/directory/directory.types';
import { FormDialogComponent } from '@shared/form-dialog/form-dialog.component';
import { TextInputComponent } from '@shared/text-input/text-input.component';
import { SelectComponent, SelectOption } from '@shared/select/select.component';

// =============================================================================
// StudentsListComponent
// =============================================================================
// Listado paginado de estudiantes con busqueda client-side, carga
// incremental y modal de creacion. Reutiliza <stl-form-dialog> +
// <stl-text-input> + <stl-select>; el modal crea la persona inline
// junto con el estudiante en una sola peticion POST.
// =============================================================================

@Component({
  selector: 'stl-students-list',
  imports: [
    ReactiveFormsModule,
    RouterLink,
    FormDialogComponent,
    TextInputComponent,
    SelectComponent,
  ],
  templateUrl: './students-list.component.html',
  styleUrl: './students-list.component.scss',
})
export class StudentsListComponent {
  protected readonly createFormId = 'create-student-form';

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

  protected readonly items = signal<StudentResponse[]>([]);
  protected readonly nextCursor = signal<string | null>(null);
  protected readonly loading = signal(false);
  protected readonly searchTerm = signal('');

  protected readonly hasMore = computed(() => this.nextCursor() !== null);
  protected readonly isEmpty = computed(() => this.items().length === 0 && !this.loading());

  protected readonly filtered = computed(() => {
    const term = this.searchTerm().trim().toLowerCase();
    if (!term) {
      return this.items();
    }
    return this.items().filter((s) => {
      const haystack = `${s.person.first_names} ${s.person.last_names} ${s.student_code ?? ''}`.toLowerCase();
      return haystack.includes(term);
    });
  });

  // ── Estado del modal de creación ──────────────────────────────────────

  protected readonly createOpen = signal(false);
  protected readonly createSubmitting = signal(false);
  protected readonly createError = signal<string | null>(null);

  protected readonly createForm = new FormGroup({
    first_names: new FormControl('', { nonNullable: true, validators: [Validators.required] }),
    last_names: new FormControl('', { nonNullable: true, validators: [Validators.required] }),
    document_type: new FormControl('V', { nonNullable: true }),
    document_number: new FormControl('', { nonNullable: true }),
    gender: new FormControl('female', { nonNullable: true }),
    birth_date: new FormControl('', { nonNullable: true }),
    phone: new FormControl('', { nonNullable: true }),
    email: new FormControl('', { nonNullable: true, validators: [Validators.email] }),
    student_code: new FormControl('', { nonNullable: true }),
    admission_date: new FormControl('', { nonNullable: true }),
  });

  constructor() {
    this.loadPage(null);
  }

  protected loadPage(cursor: string | null): void {
    this.loading.set(true);
    this.directory
      .listStudents(cursor === null ? undefined : { cursor })
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (page: Page<StudentResponse>) => {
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

  // ── Crear estudiante ──────────────────────────────────────────────────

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
      student_code: '',
      admission_date: '',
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
    const request: CreateStudentRequest = {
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
      student_code: raw.student_code.trim() || undefined,
      admission_date: raw.admission_date || undefined,
    };
    this.directory
      .createStudent(request)
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (created) => {
          this.items.update((current) => [created, ...current]);
          this.createSubmitting.set(false);
          this.createOpen.set(false);
        },
        error: (err) => {
          this.createSubmitting.set(false);
          this.createError.set(err?.error?.message ?? 'No se pudo crear el estudiante.');
        },
      });
  }
}
