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
  GenderType,
  PersonProfilesResponse,
  PersonResponse,
  UpdatePersonRequest,
} from '@features/directory/directory.types';
import { personInitials, personAvatarTone } from '@features/directory/utils/person-presentation';
import { DateInputComponent } from '@shared/date-input/date-input.component';
import { ConfirmDialogComponent } from '@shared/confirm-dialog/confirm-dialog.component';
import { ToastService } from '@shared/toast/toast.service';
import { FormDialogComponent } from '@shared/form-dialog/form-dialog.component';
import { SelectComponent, SelectOption } from '@shared/select/select.component';
import { TextInputComponent } from '@shared/text-input/text-input.component';
import { IconComponent } from '@shared/icon/icon.component';

// =============================================================================
// PersonDetailComponent
// =============================================================================
// Vista de lectura de una persona con edición inline (modal) y borrado
// lógico. La edición de `document_type` / `document_number` se difiere a
// una iteración corta aparte (ver deuda pendiente).
// =============================================================================

const GENDER_OPTIONS: readonly SelectOption[] = [
  { value: 'female', label: 'Femenino' },
  { value: 'male', label: 'Masculino' },
  { value: 'other', label: 'Otro' },
];

const GENDER_LABELS = new Map(GENDER_OPTIONS.map((g) => [g.value, g.label]));

const DOCUMENT_TYPE_LABELS = new Map([
  ['V', 'Venezolano'],
  ['E', 'Extranjero'],
  ['P', 'Pasaporte'],
]);

const EMPLOYEE_TYPE_LABELS = new Map([
  ['teacher', 'Docente'],
  ['administrative', 'Administrativo'],
  ['director', 'Director'],
  ['coordinator', 'Coordinador'],
]);

interface ProfileLink {
  label: string;
  detail: string;
  route: string[];
}

@Component({
  selector: 'stl-person-detail',
  imports: [
    ReactiveFormsModule,
    RouterLink,
    ConfirmDialogComponent,
    DateInputComponent,
    FormDialogComponent,
    SelectComponent,
    TextInputComponent,
    IconComponent,
  ],
  templateUrl: './person-detail.component.html',
  styleUrl: './person-detail.component.scss',
})
export class PersonDetailComponent {
  readonly id = input('');

  protected readonly genderOptions = GENDER_OPTIONS;
  protected readonly editFormId = 'edit-person-form';

  private readonly directory = inject(DirectoryService);
  private readonly destroyRef = inject(DestroyRef);
  private readonly session = inject(SessionService);

  protected readonly canManage = computed(() => this.session.can(Permission.PersonManage));
  private readonly toast = inject(ToastService);
  private readonly router = inject(Router);

  protected readonly person = signal<PersonResponse | null>(null);
  protected readonly profiles = signal<PersonProfilesResponse | null>(null);
  protected readonly loading = signal(false);
  protected readonly notFound = signal(false);
  protected readonly loadError = signal<string | null>(null);

  // ── Estado del modal de edición ──────────────────

  protected readonly editOpen = signal(false);
  protected readonly editSubmitting = signal(false);
  protected readonly editError = signal<string | null>(null);

  protected readonly editForm = new FormGroup({
    first_names: new FormControl('', { nonNullable: true, validators: [Validators.required] }),
    last_names: new FormControl('', { nonNullable: true, validators: [Validators.required] }),
    gender: new FormControl('female', { nonNullable: true }),
    birth_date: new FormControl('', { nonNullable: true }),
    address: new FormControl('', { nonNullable: true }),
    phone: new FormControl('', { nonNullable: true }),
    email: new FormControl('', { nonNullable: true, validators: [Validators.email] }),
  });

  // ── Estado del modal de confirmación de borrado ──────

  protected readonly deleteOpen = signal(false);
  protected readonly deleteSubmitting = signal(false);
  protected readonly deleteError = signal<string | null>(null);

  protected readonly fullName = computed(() => {
    const p = this.person();
    return p ? `${p.first_names} ${p.last_names}` : '';
  });

  protected readonly initials = computed(() => {
    const p = this.person();
    return p ? personInitials(p.first_names, p.last_names) : '?';
  });

  protected readonly avatarTone = computed(() => {
    const p = this.person();
    return p ? personAvatarTone(p.first_names, p.last_names) : 'bg-brand-300 text-brand-700';
  });

  protected readonly genderLabel = computed(() => {
    const g = this.person()?.gender;
    if (!g) return null;
    return GENDER_LABELS.get(g) ?? g;
  });

  protected readonly documentLabel = computed(() => {
    const p = this.person();
    if (!p || !p.document_type || !p.document_number) return null;
    const typeLabel = DOCUMENT_TYPE_LABELS.get(p.document_type) ?? p.document_type;
    return `${typeLabel} ${p.document_number}`;
  });

  /** Perfiles activos de la persona, con su ruta de detalle. */
  protected readonly profileLinks = computed<ProfileLink[]>(() => {
    const profiles = this.profiles();
    if (!profiles) return [];
    const links: ProfileLink[] = [];
    if (profiles.employee) {
      links.push({
        label: 'Empleado',
        detail:
          EMPLOYEE_TYPE_LABELS.get(profiles.employee.employee_type) ??
          profiles.employee.employee_type,
        route: ['/directory/employees', profiles.employee.id],
      });
    }
    if (profiles.student) {
      links.push({
        label: 'Estudiante',
        detail: profiles.student.student_code ?? 'Sin código',
        route: ['/directory/students', profiles.student.id],
      });
    }
    if (profiles.guardian) {
      links.push({
        label: 'Representante',
        detail: profiles.guardian.occupation ?? 'Sin ocupación',
        route: ['/directory/guardians', profiles.guardian.id],
      });
    }
    return links;
  });

  protected readonly birthDateLabel = computed(() => {
    const bd = this.person()?.birth_date;
    if (!bd) return null;
    return new Intl.DateTimeFormat('es-VE', {
      day: '2-digit',
      month: 'long',
      year: 'numeric',
    }).format(parseLocalDate(bd));
  });

  constructor() {
    effect(() => {
      const id = this.id();
      if (id && this.person()?.id !== id) {
        this.load(id);
      }
    });
  }

  // ── Edición ──────────────────────────────────────

  protected openEditDialog(): void {
    const p = this.person();
    if (!p) return;
    this.editError.set(null);
    this.editForm.reset({
      first_names: p.first_names,
      last_names: p.last_names,
      gender: p.gender,
      birth_date: p.birth_date ?? '',
      address: p.address ?? '',
      phone: p.phone ?? '',
      email: p.email ?? '',
    });
    this.editOpen.set(true);
  }

  protected closeEditDialog(): void {
    this.editOpen.set(false);
  }

  protected submitEdit(): void {
    const p = this.person();
    if (!p) return;
    if (this.editForm.invalid) {
      this.editForm.markAllAsTouched();
      return;
    }
    this.editSubmitting.set(true);
    this.editError.set(null);
    const raw = this.editForm.getRawValue();
    const body: UpdatePersonRequest = {
      first_names: raw.first_names.trim(),
      last_names: raw.last_names.trim(),
      gender: (raw.gender || undefined) as GenderType | undefined,
      birth_date: raw.birth_date || null,
      address: raw.address.trim() || undefined,
      phone: raw.phone.trim() || undefined,
      // El email se precarga con `person.email`: si el usuario lo borra, la
      // cadena vacía limpia el contacto de forma intencional (no silenciosa).
      email: raw.email.trim(),
    };
    this.directory
      .updatePerson(p.id, body)
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (updated) => {
          this.person.set(updated);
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
    const p = this.person();
    if (!p) return;
    this.deleteSubmitting.set(true);
    this.deleteError.set(null);
    this.directory
      .softDeletePerson(p.id)
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: () => {
          this.deleteSubmitting.set(false);
          this.deleteOpen.set(false);
          this.toast.success('Persona eliminada.');
          this.router.navigate(['/directory']);
        },
        error: (err) => {
          this.deleteSubmitting.set(false);
          this.deleteError.set(getApiErrorMessage(err, 'No se pudo eliminar la persona.'));
        },
      });
  }

  // ── Carga ──────────────────────────────────────────

  private loadProfiles(id: string): void {
    this.directory
      .getPersonProfiles(id)
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (profiles) => this.profiles.set(profiles),
        // Los perfiles son complementarios: si fallan, la persona sigue visible.
        error: () => this.profiles.set(null),
      });
  }

  private load(id: string): void {
    this.loading.set(true);
    this.loadError.set(null);
    this.profiles.set(null);
    this.directory
      .getPerson(id)
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (p) => {
          this.person.set(p);
          this.loading.set(false);
          this.loadProfiles(id);
        },
        error: (err) => {
          if (getApiErrorStatus(err) === 404) {
            this.notFound.set(true);
          } else {
            this.loadError.set(getApiErrorMessage(err, 'No se pudo cargar la persona.'));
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