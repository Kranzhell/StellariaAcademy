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
import { FormControl, FormGroup, ReactiveFormsModule } from '@angular/forms';
import { takeUntilDestroyed } from '@angular/core/rxjs-interop';

import { getApiErrorStatus, getApiErrorMessage } from '@core/errors/api-error';
import { parseLocalDate } from '@core/utils/local-date';
import { Permission } from '@core/auth/permissions';
import { SessionService } from '@core/session/session.service';
import { DirectoryService } from '@features/directory/directory.service';
import {
  GuardianResponse,
  PersonResponse,
  UpdateGuardianRequest,
} from '@features/directory/directory.types';
import { personInitials, personAvatarTone } from '@features/directory/utils/person-presentation';
import { ConfirmDialogComponent } from '@shared/confirm-dialog/confirm-dialog.component';
import { ToastService } from '@shared/toast/toast.service';
import { FormDialogComponent } from '@shared/form-dialog/form-dialog.component';
import { PersonEditDialogComponent } from '@shared/person-edit-dialog/person-edit-dialog.component';
import { TextInputComponent } from '@shared/text-input/text-input.component';
import { IconComponent } from '@shared/icon/icon.component';

const DOCUMENT_TYPE_LABELS = new Map([
  ['V', 'Venezolano'],
  ['E', 'Extranjero'],
  ['P', 'Pasaporte'],
]);

// =============================================================================
// GuardianDetailComponent
// =============================================================================
// Vista de lectura de un representante con edición (PATCH) y borrado
// lógico. La edición de `person` (datos de la persona vinculada) se
// difiere a una iteración corta aparte; aquí solo se permite editar la
// `occupation` del registro guardian.
// =============================================================================

@Component({
  selector: 'stl-guardian-detail',
  imports: [
    ReactiveFormsModule,
    RouterLink,
    ConfirmDialogComponent,
    FormDialogComponent,
    PersonEditDialogComponent,
    TextInputComponent,
    IconComponent,
  ],
  templateUrl: './guardian-detail.component.html',
  styleUrl: './guardian-detail.component.scss',
})
export class GuardianDetailComponent {
  readonly id = input('');

  protected readonly editFormId = 'edit-guardian-form';

  private readonly directory = inject(DirectoryService);
  private readonly destroyRef = inject(DestroyRef);
  private readonly session = inject(SessionService);

  protected readonly canManage = computed(() => this.session.can(Permission.GuardianManage));
  private readonly toast = inject(ToastService);
  private readonly router = inject(Router);

  protected readonly guardian = signal<GuardianResponse | null>(null);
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
    occupation: new FormControl('', { nonNullable: true }),
  });

  // ── Estado del modal de confirmación de borrado ──────

  protected readonly deleteOpen = signal(false);
  protected readonly deleteSubmitting = signal(false);
  protected readonly deleteError = signal<string | null>(null);

  protected readonly fullName = computed(() => {
    const g = this.guardian();
    return g ? `${g.person.first_names} ${g.person.last_names}` : '';
  });

  protected readonly initials = computed(() => {
    const g = this.guardian();
    return g ? personInitials(g.person.first_names, g.person.last_names) : '?';
  });

  protected readonly avatarTone = computed(() => {
    const g = this.guardian();
    return g
      ? personAvatarTone(g.person.first_names, g.person.last_names)
      : 'bg-(--stl-sunken) text-(--stl-ink-muted)';
  });

  protected readonly documentLabel = computed(() => {
    const p = this.guardian()?.person;
    if (!p || !p.document_type || !p.document_number) return null;
    return `${DOCUMENT_TYPE_LABELS.get(p.document_type) ?? p.document_type} ${p.document_number}`;
  });

  protected readonly birthDateLabel = computed(() => {
    const birthDate = this.guardian()?.person.birth_date;
    if (!birthDate) return null;
    return new Intl.DateTimeFormat('es-VE', {
      day: '2-digit',
      month: 'long',
      year: 'numeric',
    }).format(parseLocalDate(birthDate));
  });

  protected readonly addressLabel = computed(() => this.guardian()?.person.address ?? null);

  constructor() {
    effect(() => {
      const id = this.id();
      if (id && this.guardian()?.id !== id) {
        this.load(id);
      }
    });
  }

  // ── Edición ──────────────────────────────────────

  protected openEditDialog(): void {
    const g = this.guardian();
    if (!g) return;
    this.editError.set(null);
    this.editForm.reset({ occupation: g.occupation ?? '' });
    this.editOpen.set(true);
  }

  protected closeEditDialog(): void {
    this.editOpen.set(false);
  }

  protected submitEdit(): void {
    const g = this.guardian();
    if (!g) return;
    if (this.editForm.invalid) {
      this.editForm.markAllAsTouched();
      return;
    }
    this.editSubmitting.set(true);
    this.editError.set(null);
    const raw = this.editForm.getRawValue();
    const body: UpdateGuardianRequest = {
      occupation: raw.occupation.trim() || undefined,
    };
    this.directory
      .updateGuardian(g.id, body)
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (updated) => {
          this.guardian.set(updated);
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
    const g = this.guardian();
    if (!g) return;
    this.deleteSubmitting.set(true);
    this.deleteError.set(null);
    this.directory
      .softDeleteGuardian(g.id)
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: () => {
          this.deleteSubmitting.set(false);
          this.deleteOpen.set(false);
          this.toast.success('Representante eliminado.');
          this.router.navigate(['/directory/guardians']);
        },
        error: (err) => {
          this.deleteSubmitting.set(false);
          this.deleteError.set(getApiErrorMessage(err, 'No se pudo eliminar el representante.'));
        },
      });
  }

  // ── Carga ──────────────────────────────────────────

  private load(id: string): void {
    this.loading.set(true);
    this.loadError.set(null);
    this.directory
      .getGuardian(id)
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (g) => {
          this.guardian.set(g);
          this.loading.set(false);
        },
        error: (err) => {
          if (getApiErrorStatus(err) === 404) {
            this.notFound.set(true);
          } else {
            this.loadError.set(getApiErrorMessage(err, 'No se pudo cargar el representante.'));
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