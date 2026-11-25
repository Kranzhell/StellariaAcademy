import { Component, DestroyRef, computed, inject, signal } from '@angular/core';
import { RouterLink } from '@angular/router';
import { FormControl, FormGroup, ReactiveFormsModule, Validators } from '@angular/forms';
import { takeUntilDestroyed } from '@angular/core/rxjs-interop';
import { debounceTime } from 'rxjs';

import { getApiErrorMessage } from '@core/errors/api-error';
import { Permission } from '@core/auth/permissions';
import { SessionService } from '@core/session/session.service';
import { DirectoryService } from '@features/directory/directory.service';
import {
  CreateGuardianRequest,
  DocumentType,
  GuardianResponse,
  Page,
  PersonSearchHit,
} from '@features/directory/directory.types';
import {
  documentNumberValidator,
  optionalDocumentPayload,
} from '@features/directory/utils/optional-document';
import { personInitials, personAvatarTone } from '@features/directory/utils/person-presentation';
import { FormDialogComponent } from '@shared/form-dialog/form-dialog.component';
import { IconComponent } from '@shared/icon/icon.component';
import { PersonLookupComponent } from '@shared/person-lookup/person-lookup.component';
import { SelectComponent, SelectOption } from '@shared/select/select.component';
import { TextInputComponent } from '@shared/text-input/text-input.component';

const PAGE_SIZE = 25;

// =============================================================================
// GuardiansListComponent
// =============================================================================
// Listado paginado de representantes con búsqueda en servidor. El alta es un
// `stl-form-dialog` directo (sin wizard): primero se busca la persona por
// documento; si ya es representante el lookup muestra su ficha (bloquea el
// duplicado), si no lo es se usa esta persona. También se puede registrar una
// persona nueva con campos inline.
// =============================================================================

const DOCUMENT_TYPE_OPTIONS: ReadonlyArray<SelectOption> = [
  { value: 'V', label: 'V' },
  { value: 'E', label: 'E' },
  { value: 'P', label: 'P' },
];

@Component({
  selector: 'stl-guardians-list',
  imports: [
    ReactiveFormsModule,
    RouterLink,
    FormDialogComponent,
    IconComponent,
    PersonLookupComponent,
    SelectComponent,
    TextInputComponent,
  ],
  templateUrl: './guardians-list.component.html',
  styleUrl: './guardians-list.component.scss',
})
export class GuardiansListComponent {
  protected readonly createFormId = 'create-guardian-form';
  protected readonly documentTypeOptions = DOCUMENT_TYPE_OPTIONS;

  private readonly directory = inject(DirectoryService);
  private readonly destroyRef = inject(DestroyRef);
  private readonly session = inject(SessionService);

  protected readonly canManage = computed(() => this.session.can(Permission.GuardianManage));

  protected readonly items = signal<GuardianResponse[]>([]);
  protected readonly page = signal(1);
  protected readonly totalPages = signal(1);
  protected readonly loading = signal(false);
  protected readonly loadError = signal<string | null>(null);
  protected readonly searchTerm = signal('');
  protected readonly searchControl = new FormControl('', { nonNullable: true });

  protected readonly hasMore = computed(() => this.page() < this.totalPages());
  protected readonly isEmpty = computed(
    () =>
      this.items().length === 0 &&
      !this.loading() &&
      !this.loadError() &&
      this.searchTerm().trim().length === 0,
  );
  protected readonly hasNoMatches = computed(
    () =>
      this.searchTerm().trim().length > 0 && this.items().length === 0 && !this.loading(),
  );

  // ── Estado del alta ─────────────────────────────────

  protected readonly createOpen = signal(false);
  protected readonly createSubmitting = signal(false);
  protected readonly createError = signal<string | null>(null);
  /** Persona ya existente elegida con «Usar esta persona». */
  protected readonly selectedPerson = signal<PersonSearchHit | null>(null);
  /** Alterna entre reutilizar una persona y registrar una nueva inline. */
  protected readonly registerNew = signal(false);

  protected readonly createForm = new FormGroup({
    first_names: new FormControl('', { nonNullable: true }),
    last_names: new FormControl('', { nonNullable: true }),
    document_type: new FormControl<DocumentType>('V', { nonNullable: true }),
    document_number: new FormControl('', {
      nonNullable: true,
      validators: [Validators.required, documentNumberValidator()],
    }),
    occupation: new FormControl('', { nonNullable: true }),
    phone: new FormControl('', { nonNullable: true }),
    email: new FormControl('', { nonNullable: true, validators: [Validators.email] }),
  });

  constructor() {
    this.searchControl.valueChanges
      .pipe(debounceTime(300), takeUntilDestroyed(this.destroyRef))
      .subscribe((value) => {
        this.searchTerm.set(value.trim());
        this.reload();
      });

    this.loadPage(1);
  }

  /** Reinicia la paginación al cambiar la búsqueda en servidor. */
  private reload(): void {
    this.items.set([]);
    this.page.set(1);
    this.totalPages.set(1);
    this.loadPage(1);
  }

  protected loadPage(page: number): void {
    this.loading.set(true);
    this.loadError.set(null);
    const q = this.searchTerm().trim();
    this.directory
      .listGuardians({ page, page_size: PAGE_SIZE, ...(q ? { q } : {}) })
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (result: Page<GuardianResponse>) => {
          this.items.update((current) =>
            page === 1 ? result.items : [...current, ...result.items],
          );
          this.page.set(result.page);
          this.totalPages.set(result.total_pages);
          this.loading.set(false);
        },
        error: (err) => {
          this.loadError.set(getApiErrorMessage(err, 'No se pudieron cargar los representantes.'));
          this.loading.set(false);
        },
      });
  }

  protected retryLoad(): void {
    this.loadError.set(null);
    this.loadPage(1);
  }

  protected loadMore(): void {
    if (this.hasMore() && !this.loading()) {
      this.loadPage(this.page() + 1);
    }
  }

  protected clearSearch(): void {
    this.searchControl.setValue('', { emitEvent: false });
    this.searchTerm.set('');
    this.reload();
  }

  protected initialsOf(g: GuardianResponse): string {
    return personInitials(g.person.first_names, g.person.last_names);
  }

  protected toneFor(g: GuardianResponse): string {
    return personAvatarTone(g.person.first_names, g.person.last_names);
  }

  // ── Alta de representante ────────────────────────────

  protected openCreateDialog(): void {
    this.createError.set(null);
    this.selectedPerson.set(null);
    this.registerNew.set(false);
    this.createForm.reset({
      first_names: '',
      last_names: '',
      document_type: 'V',
      document_number: '',
      occupation: '',
      phone: '',
      email: '',
    });
    this.createOpen.set(true);
  }

  protected closeCreateDialog(): void {
    this.createOpen.set(false);
  }

  protected setRegisterNew(registerNew: boolean): void {
    this.createError.set(null);
    this.registerNew.set(registerNew);
    if (registerNew) {
      this.selectedPerson.set(null);
    }
  }

  /** «No registrada aún» abre directo el alta nueva con la cédula escrita. */
  protected startNewFromLookup(): void {
    const { document_type, document_number } = this.createForm.getRawValue();
    this.setRegisterNew(true);
    this.createForm.patchValue({ document_type, document_number });
  }

  /** El lookup ya bloquea a quien tiene perfil; aquí solo guardamos la id. */
  protected onPersonSelected(person: PersonSearchHit): void {
    this.createError.set(null);
    this.selectedPerson.set(person);
  }

  /** Sincroniza el documento escrito en el lookup con el alta nueva inline. */
  protected onDocumentChange(document: {
    document_type: DocumentType;
    document_number: string;
  }): void {
    this.createForm.patchValue({
      document_type: document.document_type,
      document_number: document.document_number,
    });
  }

  protected submitCreate(): void {
    if (this.createSubmitting()) return;
    this.createError.set(null);

    const raw = this.createForm.getRawValue();
    if (this.registerNew()) {
      if (!raw.first_names.trim() || !raw.last_names.trim()) {
        this.createForm.controls.first_names.markAsTouched();
        this.createForm.controls.last_names.markAsTouched();
        this.createError.set('Completa nombres y apellidos de la persona nueva.');
        return;
      }
      if (
        this.createForm.controls.document_number.invalid ||
        this.createForm.controls.email.invalid
      ) {
        this.createForm.controls.document_number.markAsTouched();
        this.createForm.controls.email.markAsTouched();
        this.createError.set('Revisa el documento y el correo del representante.');
        return;
      }
    } else if (!this.selectedPerson()) {
      this.createError.set('Busca una persona y pulsa «Usar esta persona» para continuar.');
      return;
    }

    const document = optionalDocumentPayload(raw);
    const request: CreateGuardianRequest = {
      ...(this.registerNew()
        ? {
            person: {
              first_names: raw.first_names.trim(),
              last_names: raw.last_names.trim(),
              document_type: document.document_type,
              document_number: document.document_number,
              phone: raw.phone.trim() || undefined,
              email: raw.email.trim() || undefined,
            },
          }
        : { person_id: this.selectedPerson()!.id }),
      occupation: raw.occupation.trim() || undefined,
    };

    this.createSubmitting.set(true);
    this.directory
      .createGuardian(request)
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (created) => {
          this.items.update((current) => [created, ...current]);
          this.createSubmitting.set(false);
          this.createOpen.set(false);
        },
        error: (err) => {
          this.createSubmitting.set(false);
          this.createError.set(getApiErrorMessage(err, 'No se pudo crear el representante.'));
        },
      });
  }
}
