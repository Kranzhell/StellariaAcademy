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
import { personInitials, personAvatarTone } from '@features/directory/utils/person-presentation';
import { DateInputComponent } from '@shared/date-input/date-input.component';
import { FormDialogComponent } from '@shared/form-dialog/form-dialog.component';
import { TextInputComponent } from '@shared/text-input/text-input.component';
import { SelectComponent, SelectOption } from '@shared/select/select.component';
import { WizardStepsComponent, WizardStep } from '@shared/wizard-steps/wizard-steps.component';

// =============================================================================
// StudentsListComponent
// =============================================================================
// Listado paginado de estudiantes con busqueda client-side, carga
// incremental y wizard de creacion en 3 pasos:
// Persona Identidad / Persona Documento y contacto / Estudiante.
// =============================================================================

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

const STEPS: ReadonlyArray<WizardStep> = [
  { id: 'identity', label: 'Persona · Identidad' },
  { id: 'document', label: 'Persona · Documento y contacto' },
  { id: 'student', label: 'Estudiante' },
];

const FIELDS_BY_STEP: ReadonlyArray<ReadonlyArray<string>> = [
  ['first_names', 'last_names', 'gender', 'birth_date'],
  ['document_type', 'document_number', 'phone', 'email'],
  ['student_code', 'admission_date'],
];

@Component({
  selector: 'stl-students-list',
  imports: [
    ReactiveFormsModule,
    RouterLink,
    DateInputComponent,
    FormDialogComponent,
    TextInputComponent,
    SelectComponent,
    WizardStepsComponent,
  ],
  templateUrl: './students-list.component.html',
  styleUrl: './students-list.component.scss',
})
export class StudentsListComponent {
  protected readonly createFormId = 'create-student-form';

  protected readonly genderOptions = GENDER_OPTIONS;
  protected readonly documentTypeOptions = DOCUMENT_TYPE_OPTIONS;
  protected readonly steps = STEPS;

  private readonly directory = inject(DirectoryService);
  private readonly destroyRef = inject(DestroyRef);

  protected readonly items = signal<StudentResponse[]>([]);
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
    return this.items().filter((s) => {
      const haystack = `${s.person.first_names} ${s.person.last_names} ${s.student_code ?? ''}`.toLowerCase();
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

  protected clearSearch(): void {
    this.searchTerm.set('');
  }

  protected initialsOf(s: StudentResponse): string {
    return personInitials(s.person.first_names, s.person.last_names);
  }

  protected toneFor(s: StudentResponse): string {
    return personAvatarTone(s.person.first_names, s.person.last_names);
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
      student_code: '',
      admission_date: '',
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