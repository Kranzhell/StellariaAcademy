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
import { fetchAllPages } from '@core/utils/fetch-all-pages.util';
import { parseLocalDate } from '@core/utils/local-date';
import { Permission, Role } from '@core/auth/permissions';
import { SessionService } from '@core/session/session.service';
import { maxFutureDateValidator } from '@core/validators/date.validators';
import { phoneValidator, trimmedRequired } from '@core/validators/form.validators';
import { DirectoryService } from '@features/directory/directory.service';
import {
  CreateGuardianRequest,
  GuardianRelationship,
  LinkGuardianRequest,
  PersonResponse,
  PersonSearchHit,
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
import { PersonEditDialogComponent } from '@shared/person-edit-dialog/person-edit-dialog.component';
import { PersonLookupComponent } from '@shared/person-lookup/person-lookup.component';
import { SelectComponent, SelectOption } from '@shared/select/select.component';
import { TextInputComponent } from '@shared/text-input/text-input.component';
import { IconComponent } from '@shared/icon/icon.component';
import { DocumentNumberMaskDirective } from '@shared/masks/document-number.mask.directive';
import { PhoneMaskDirective } from '@shared/masks/phone.mask.directive';

// =============================================================================
// StudentDetailComponent
// =============================================================================
// Vista de lectura de un estudiante con edición (PATCH), borrado lógico,
// gestión de representantes vinculados (link/unlink). El modal busca personas
// en el servidor y permite reutilizar un representante existente o registrar
// uno nuevo y vincularlo en el mismo paso.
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
    DocumentNumberMaskDirective,
    PhoneMaskDirective,
    PersonEditDialogComponent,
    PersonLookupComponent,
    SelectComponent,
    TextInputComponent,
    IconComponent,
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
  /** El docente llega desde «Mi Curso»: ficha de solo lectura con otra salida. */
  protected readonly isTeacher = computed(() => this.session.role() === Role.Teacher);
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

  /** Modal reutilizable de datos personales (persona vinculada). */
  protected readonly personEditOpen = signal(false);

  protected readonly editForm = new FormGroup({
    admission_date: new FormControl('', { nonNullable: true, validators: [maxFutureDateValidator()] }),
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
  protected readonly linkMode = signal<'existing' | 'new'>('existing');
  /** Persona elegida en el buscador (solo lectura en el modal). */
  protected readonly selectedPerson = signal<PersonSearchHit | null>(null);
  /** La persona existe, pero aún no tiene perfil de representante. */
  protected readonly guardianNotRegistered = signal(false);

  protected readonly linkForm = new FormGroup({
    guardian_id: new FormControl('', { nonNullable: true, validators: [Validators.required] }),
    relationship: new FormControl('', { nonNullable: true, validators: [Validators.required] }),
    is_primary: new FormControl(false, { nonNullable: true }),
    can_pick_up: new FormControl(false, { nonNullable: true }),
    receives_notifications: new FormControl(true, { nonNullable: true }),
  });

  /** Alta de un representante nuevo y su vínculo en un solo paso. */
  protected readonly createGuardianForm = new FormGroup({
    first_names: new FormControl('', {
      nonNullable: true,
      validators: [Validators.required, trimmedRequired],
    }),
    last_names: new FormControl('', {
      nonNullable: true,
      validators: [Validators.required, trimmedRequired],
    }),
    document_type: new FormControl('V', { nonNullable: true }),
    document_number: new FormControl('', {
      nonNullable: true,
      validators: [documentNumberValidator()],
    }),
    phone: new FormControl('', { nonNullable: true, validators: [phoneValidator()] }),
    email: new FormControl('', { nonNullable: true, validators: [Validators.email] }),
    occupation: new FormControl('', { nonNullable: true }),
    relationship: new FormControl('', { nonNullable: true, validators: [Validators.required] }),
    is_primary: new FormControl(false, { nonNullable: true }),
    can_pick_up: new FormControl(false, { nonNullable: true }),
    receives_notifications: new FormControl(true, { nonNullable: true }),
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
    return s
      ? personAvatarTone(s.person.first_names, s.person.last_names)
      : 'bg-(--stl-sunken) text-(--stl-ink-muted)';
  });

  protected readonly admissionLabel = computed(() => this.formatDate(this.student()?.admission_date ?? null));
  protected readonly exitLabel = computed(() => this.formatDate(this.student()?.exit_date ?? null));

  /** Documento informativo de la ficha (sin enlace a la vista de personas). */
  protected readonly personDocumentLabel = computed(() => {
    const person = this.student()?.person;
    if (!person?.document_type || !person.document_number) return null;
    return `${person.document_type} · ${person.document_number}`;
  });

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

  /** Tras guardar los datos personales se recarga la ficha completa. */
  protected onPersonSaved(_updated: PersonResponse): void {
    this.personEditOpen.set(false);
    this.load(this.id());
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
    this.selectedPerson.set(null);
    this.guardianNotRegistered.set(false);
    this.linkOpen.set(true);
  }

  protected setLinkMode(mode: 'existing' | 'new'): void {
    this.linkError.set(null);
    this.linkMode.set(mode);
  }

  protected closeLinkDialog(): void {
    this.linkOpen.set(false);
  }

  /**
   * Se dispara al reutilizar una persona desde <stl-person-lookup>. Solo se
   * puede vincular si ya tiene perfil de representante; el alta del perfil se
   * hace desde el listado de Representantes.
   */
  protected onGuardianFound(person: PersonSearchHit): void {
    this.selectedPerson.set(person);
    const guardianId = person.profiles.guardian?.id ?? '';
    this.linkForm.controls.guardian_id.setValue(guardianId);
    this.linkForm.controls.guardian_id.markAsTouched();
    this.guardianNotRegistered.set(!guardianId);
    if (!guardianId) {
      this.linkError.set(
        'Esta persona aún no es representante: regístrala desde Representantes antes de vincularla.',
      );
    } else {
      this.linkError.set(null);
    }
  }

  protected submitLink(): void {
    const s = this.student();
    if (!s) return;
    if (this.guardianNotRegistered()) {
      this.linkError.set(
        'Esta persona aún no es representante: regístrala desde Representantes antes de vincularla.',
      );
      return;
    }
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
    // `page_size: 100` es el tamaño de chunk de `fetchAllPages`, no un
    // truncamiento: se recorren todas las páginas hasta agotar el catálogo.
    fetchAllPages((page: number) =>
      this.directory.listStudentGuardians(id, { page, page_size: 100 }),
    )
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (links) => this.links.set(links),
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