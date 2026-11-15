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
import { switchMap } from 'rxjs';

import { getApiErrorStatus, getApiErrorMessage } from '@core/errors/api-error';
import { parseLocalDate } from '@core/utils/local-date';
import { Permission } from '@core/auth/permissions';
import { SessionService } from '@core/session/session.service';
import { DirectoryService } from '@features/directory/directory.service';
import {
  CreateGuardianRequest,
  GuardianRelationship,
  GuardianResponse,
  LinkGuardianRequest,
  StudentGuardianResponse,
  StudentResponse,
  UpdateStudentRequest,
} from '@features/directory/directory.types';
import {
  documentNumberValidator,
  optionalDocumentPayload,
} from '@features/directory/utils/optional-document';
import { personInitials, personAvatarTone } from '@features/directory/utils/person-presentation';
import { ConfirmDialogComponent } from '@shared/confirm-dialog/confirm-dialog.component';
import { ToastService } from '@shared/toast/toast.service';
import { DateInputComponent } from '@shared/date-input/date-input.component';
import { FormDialogComponent } from '@shared/form-dialog/form-dialog.component';
import { SelectComponent, SelectOption } from '@shared/select/select.component';
import { TextInputComponent } from '@shared/text-input/text-input.component';

// =============================================================================
// StudentDetailComponent
// =============================================================================
// Vista de lectura de un estudiante con edición (PATCH), borrado lógico,
// gestión de representantes vinculados (link/unlink) y lista de los
// representantes activos. El modal permite elegir un representante existente
// (hasta 100 candidatos, filtrados client-side) o registrar uno nuevo y
// vincularlo en el mismo paso.
// =============================================================================

const RELATIONSHIP_OPTIONS: readonly SelectOption[] = [
  { value: 'mother', label: 'Madre' },
  { value: 'father', label: 'Padre' },
  { value: 'grandparent', label: 'Abuelo/a' },
  { value: 'sibling', label: 'Hermano/a' },
  { value: 'tutor', label: 'Tutor/a' },
  { value: 'other', label: 'Otro' },
];

const DOCUMENT_TYPE_OPTIONS: readonly SelectOption[] = [
  { value: 'V', label: 'Venezolano (V)' },
  { value: 'E', label: 'Extranjero (E)' },
  { value: 'P', label: 'Pasaporte (P)' },
];

const RELATIONSHIP_LABELS = new Map(
  RELATIONSHIP_OPTIONS.map((option) => [option.value, option.label]),
);

@Component({
  selector: 'stl-student-detail',
  imports: [
    ReactiveFormsModule,
    RouterLink,
    ConfirmDialogComponent,
    DateInputComponent,
    FormDialogComponent,
    SelectComponent,
    TextInputComponent,
  ],
  templateUrl: './student-detail.component.html',
  styleUrl: './student-detail.component.scss',
})
export class StudentDetailComponent {
  readonly id = input('');

  protected readonly editFormId = 'edit-student-form';
  protected readonly linkFormId = 'link-guardian-form';
  protected readonly createGuardianFormId = 'create-guardian-from-student-form';
  protected readonly relationshipOptions = RELATIONSHIP_OPTIONS;
  protected readonly documentTypeOptions = DOCUMENT_TYPE_OPTIONS;

  private readonly directory = inject(DirectoryService);
  private readonly destroyRef = inject(DestroyRef);
  private readonly session = inject(SessionService);

  protected readonly canManage = computed(() => this.session.can(Permission.StudentManage));
  private readonly toast = inject(ToastService);
  private readonly router = inject(Router);

  protected readonly student = signal<StudentResponse | null>(null);
  protected readonly links = signal<StudentGuardianResponse[]>([]);
  protected readonly loading = signal(false);
  protected readonly notFound = signal(false);
  protected readonly loadError = signal<string | null>(null);

  // ── Estado del modal de edición ──────────────────

  protected readonly editOpen = signal(false);
  protected readonly editSubmitting = signal(false);
  protected readonly editError = signal<string | null>(null);

  protected readonly editForm = new FormGroup({
    student_code: new FormControl('', { nonNullable: true }),
    admission_date: new FormControl('', { nonNullable: true }),
    exit_date: new FormControl('', { nonNullable: true }),
  });

  // ── Estado del modal de confirmación de borrado ──────

  protected readonly deleteOpen = signal(false);
  protected readonly deleteSubmitting = signal(false);
  protected readonly deleteError = signal<string | null>(null);

  // ── Estado del modal de link ─────────────────────────

  protected readonly linkOpen = signal(false);
  protected readonly linkSubmitting = signal(false);
  protected readonly linkError = signal<string | null>(null);
  protected readonly linkLoadingGuardians = signal(false);
  protected readonly availableGuardians = signal<GuardianResponse[]>([]);
  protected readonly linkSearch = signal('');
  protected readonly linkMode = signal<'existing' | 'new'>('existing');

  protected readonly linkForm = new FormGroup({
    guardian_id: new FormControl('', { nonNullable: true, validators: [Validators.required] }),
    relationship: new FormControl('', { nonNullable: true, validators: [Validators.required] }),
    is_primary: new FormControl(false, { nonNullable: true }),
    can_pick_up: new FormControl(false, { nonNullable: true }),
    receives_notifications: new FormControl(true, { nonNullable: true }),
  });

  /** Alta de un representante nuevo y su vínculo en un solo paso. */
  protected readonly createGuardianForm = new FormGroup({
    first_names: new FormControl('', { nonNullable: true, validators: [Validators.required] }),
    last_names: new FormControl('', { nonNullable: true, validators: [Validators.required] }),
    document_type: new FormControl('V', { nonNullable: true }),
    document_number: new FormControl('', {
      nonNullable: true,
      validators: [documentNumberValidator()],
    }),
    phone: new FormControl('', { nonNullable: true }),
    email: new FormControl('', { nonNullable: true, validators: [Validators.email] }),
    occupation: new FormControl('', { nonNullable: true }),
    relationship: new FormControl('', { nonNullable: true, validators: [Validators.required] }),
    is_primary: new FormControl(false, { nonNullable: true }),
    can_pick_up: new FormControl(false, { nonNullable: true }),
    receives_notifications: new FormControl(true, { nonNullable: true }),
  });

  protected readonly filteredAvailableGuardians = computed<SelectOption[]>(() => {
    const term = this.linkSearch().trim().toLowerCase();
    const linkedIds = new Set(this.links().map((l) => l.guardian_id));
    return this.availableGuardians()
      .filter((g) => !linkedIds.has(g.id))
      .filter((g) => {
        if (!term) return true;
        const haystack = `${g.person.first_names} ${g.person.last_names} ${g.person.document_number ?? ''}`.toLowerCase();
        return haystack.includes(term);
      })
      .map((g) => ({
        value: g.id,
        label: `${g.person.first_names} ${g.person.last_names}`,
      }));
  });

  // ── Estado del modal de confirmación de unlink ────────

  protected readonly unlinkTarget = signal<StudentGuardianResponse | null>(null);
  protected readonly unlinkSubmitting = signal(false);
  protected readonly unlinkError = signal<string | null>(null);

  protected relationshipLabel(relationship: GuardianRelationship): string {
    return RELATIONSHIP_LABELS.get(relationship) ?? relationship;
  }

  protected readonly fullName = computed(() => {
    const s = this.student();
    return s ? `${s.person.first_names} ${s.person.last_names}` : '';
  });

  protected readonly initials = computed(() => {
    const s = this.student();
    return s ? personInitials(s.person.first_names, s.person.last_names) : '?';
  });

  protected readonly avatarTone = computed(() => {
    const s = this.student();
    return s ? personAvatarTone(s.person.first_names, s.person.last_names) : 'bg-brand-300 text-brand-700';
  });

  protected readonly admissionLabel = computed(() => this.formatDate(this.student()?.admission_date ?? null));
  protected readonly exitLabel = computed(() => this.formatDate(this.student()?.exit_date ?? null));

  constructor() {
    effect(() => {
      const id = this.id();
      if (id && this.student()?.id !== id) {
        this.load(id);
      }
    });
  }

  // ── Edición ──────────────────────────────────────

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
      admission_date: raw.admission_date || null,
      exit_date: raw.exit_date || null,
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
          this.editError.set(getApiErrorMessage(err, 'No se pudieron guardar los cambios.'));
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
          this.toast.success('Estudiante eliminado.');
          this.router.navigate(['/directory/students']);
        },
        error: (err) => {
          this.deleteSubmitting.set(false);
          this.deleteError.set(getApiErrorMessage(err, 'No se pudo eliminar el estudiante.'));
        },
      });
  }

  // ── Link representante ─────────────────────────────

  protected openLinkDialog(): void {
    this.linkError.set(null);
    this.linkMode.set('existing');
    this.linkForm.reset({
      guardian_id: '',
      relationship: '',
      is_primary: false,
      can_pick_up: false,
      receives_notifications: true,
    });
    this.createGuardianForm.reset({
      first_names: '',
      last_names: '',
      document_type: 'V',
      document_number: '',
      phone: '',
      email: '',
      occupation: '',
      relationship: '',
      is_primary: false,
      can_pick_up: false,
      receives_notifications: true,
    });
    this.linkSearch.set('');
    this.linkOpen.set(true);
    this.loadAvailableGuardians();
  }

  protected setLinkMode(mode: 'existing' | 'new'): void {
    this.linkError.set(null);
    this.linkMode.set(mode);
  }

  protected closeLinkDialog(): void {
    this.linkOpen.set(false);
  }

  protected onLinkSearch(value: string): void {
    this.linkSearch.set(value);
  }

  protected submitLink(): void {
    const s = this.student();
    if (!s) return;
    if (this.linkForm.invalid) {
      this.linkForm.markAllAsTouched();
      const invalidControls = Object.entries(this.linkForm.controls)
        .filter(([, ctrl]) => ctrl.invalid)
        .map(([name, ctrl]) => ({ name, value: JSON.stringify(ctrl.value), errors: ctrl.errors }));
      console.warn('[link-guardian] formulario inválido', invalidControls);
      this.linkError.set('Completa los campos requeridos para continuar.');
      return;
    }
    this.linkSubmitting.set(true);
    this.linkError.set(null);
    const raw = this.linkForm.getRawValue();
    const body: LinkGuardianRequest = {
      guardian_id: raw.guardian_id,
      relationship: raw.relationship as GuardianRelationship,
      is_primary: raw.is_primary,
      can_pick_up: raw.can_pick_up,
      receives_notifications: raw.receives_notifications,
    };
    this.directory
      .linkGuardian(s.id, body)
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (linked) => {
          this.links.update((current) => [...current, linked]);
          this.linkSubmitting.set(false);
          this.linkOpen.set(false);
        },
        error: (err) => {
          this.linkSubmitting.set(false);
          this.linkError.set(getApiErrorMessage(err, 'No se pudo vincular el representante.'));
        },
      });
  }

  /** Crea el representante y lo vincula al estudiante en un solo paso. */
  protected submitCreateAndLink(): void {
    const s = this.student();
    if (!s) return;
    if (this.createGuardianForm.invalid) {
      this.createGuardianForm.markAllAsTouched();
      this.linkError.set('Completa los campos requeridos para continuar.');
      return;
    }
    this.linkSubmitting.set(true);
    this.linkError.set(null);
    const raw = this.createGuardianForm.getRawValue();
    const document = optionalDocumentPayload(raw);
    const request: CreateGuardianRequest = {
      person: {
        first_names: raw.first_names.trim(),
        last_names: raw.last_names.trim(),
        document_type: document.document_type,
        document_number: document.document_number,
        phone: raw.phone.trim() || undefined,
        email: raw.email.trim() || undefined,
      },
      occupation: raw.occupation.trim() || undefined,
    };
    let phase: 'create' | 'link' = 'create';
    this.directory
      .createGuardian(request)
      .pipe(
        switchMap((created) => {
          phase = 'link';
          return this.directory.linkGuardian(s.id, {
            guardian_id: created.id,
            relationship: raw.relationship as GuardianRelationship,
            is_primary: raw.is_primary,
            can_pick_up: raw.can_pick_up,
            receives_notifications: raw.receives_notifications,
          });
        }),
        takeUntilDestroyed(this.destroyRef),
      )
      .subscribe({
        next: (linked) => {
          this.links.update((current) => [...current, linked]);
          this.linkSubmitting.set(false);
          this.linkOpen.set(false);
          this.toast.success('Representante creado y vinculado.');
        },
        error: (err) => {
          this.linkSubmitting.set(false);
          if (phase === 'link') {
            this.linkError.set(
              'El representante se creó pero no se pudo vincular. Inténtalo de nuevo desde «Elegir existente».',
            );
            this.loadAvailableGuardians();
          } else {
            this.linkError.set(
              getApiErrorMessage(err, 'No se pudo crear el representante.'),
            );
          }
        },
      });
  }

  // ── Unlink representante ───────────────────────────

  protected openUnlinkDialog(link: StudentGuardianResponse): void {
    this.unlinkError.set(null);
    this.unlinkTarget.set(link);
  }

  protected closeUnlinkDialog(): void {
    this.unlinkTarget.set(null);
  }

  protected confirmUnlink(): void {
    const s = this.student();
    const link = this.unlinkTarget();
    if (!s || !link) return;
    this.unlinkSubmitting.set(true);
    this.unlinkError.set(null);
    this.directory
      .unlinkGuardian(s.id, link.guardian_id)
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: () => {
          this.links.update((current) => current.filter((l) => l.id !== link.id));
          this.unlinkSubmitting.set(false);
          this.toast.success('Representante desvinculado.');
          this.unlinkTarget.set(null);
        },
        error: (err) => {
          this.unlinkSubmitting.set(false);
          this.unlinkError.set(getApiErrorMessage(err, 'No se pudo desvincular el representante.'));
        },
      });
  }

  // ── Carga ──────────────────────────────────────────

  private load(id: string): void {
    this.loading.set(true);
    this.loadError.set(null);
    this.directory
      .getStudent(id)
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (s) => {
          this.student.set(s);
          this.loading.set(false);
          this.loadLinks(id);
        },
        error: (err) => {
          if (getApiErrorStatus(err) === 404) {
            this.notFound.set(true);
          } else {
            this.loadError.set(getApiErrorMessage(err, 'No se pudo cargar el estudiante.'));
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


  private loadLinks(id: string): void {
    this.directory
      .listStudentGuardians(id, { page_size: 100 })
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (page) => this.links.set(page.items),
      });
  }

  private loadAvailableGuardians(): void {
    this.linkLoadingGuardians.set(true);
    this.directory
      .listGuardians({ page_size: 100 })
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (page) => {
          this.availableGuardians.set(page.items);
          this.linkLoadingGuardians.set(false);
        },
        error: () => {
          this.linkLoadingGuardians.set(false);
        },
      });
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