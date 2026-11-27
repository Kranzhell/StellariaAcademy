import { Component, DestroyRef, computed, inject, signal } from '@angular/core';
import { RouterLink } from '@angular/router';
import { FormControl, FormGroup, ReactiveFormsModule, Validators } from '@angular/forms';
import { takeUntilDestroyed } from '@angular/core/rxjs-interop';
import {
  catchError,
  debounceTime,
  distinctUntilChanged,
  map,
  of,
  startWith,
  switchMap,
} from 'rxjs';

import { getApiErrorMessage } from '@core/errors/api-error';
import { Permission } from '@core/auth/permissions';
import { SessionService } from '@core/session/session.service';
import { fieldError, phoneValidator, trimmedRequired } from '@core/validators/form.validators';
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
import { DocumentNumberMaskDirective } from '@shared/masks/document-number.mask.directive';
import { PhoneMaskDirective } from '@shared/masks/phone.mask.directive';
import { SelectComponent, SelectOption } from '@shared/select/select.component';
import { TextInputComponent } from '@shared/text-input/text-input.component';

const PAGE_SIZE = 25;

// =============================================================================
// GuardiansListComponent
// =============================================================================
// Listado paginado de representantes con búsqueda en servidor. El alta es un
// `stl-form-dialog` con TODOS los campos visibles desde el primer momento: al
// escribir la cédula se comprueba en segundo plano si ya existe como persona
// (aviso pasivo con enlace a su ficha o botón «Usar sus datos»).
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
    DocumentNumberMaskDirective,
    PhoneMaskDirective,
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
  /** Persona ya existente elegida con «Usar sus datos». */
  protected readonly selectedPerson = signal<PersonSearchHit | null>(null);
  /** Coincidencia pasiva de la cédula escrita en el formulario. */
  protected readonly documentMatch = signal<PersonSearchHit | null>(null);

  protected readonly fieldError = fieldError;

  protected readonly createForm = new FormGroup({
    first_names: new FormControl('', {
      nonNullable: true,
      validators: [Validators.required, trimmedRequired],
    }),
    last_names: new FormControl('', {
      nonNullable: true,
      validators: [Validators.required, trimmedRequired],
    }),
    document_type: new FormControl<DocumentType>('V', { nonNullable: true }),
    document_number: new FormControl('', {
      nonNullable: true,
      validators: [Validators.required, documentNumberValidator()],
    }),
    occupation: new FormControl('', { nonNullable: true }),
    phone: new FormControl('', { nonNullable: true, validators: [phoneValidator()] }),
    email: new FormControl('', { nonNullable: true, validators: [Validators.email] }),
  });

  constructor() {
    this.searchControl.valueChanges
      .pipe(debounceTime(300), takeUntilDestroyed(this.destroyRef))
      .subscribe((value) => {
        this.searchTerm.set(value.trim());
        this.reload();
      });

    // Chequeo pasivo: al escribir la cédula se consulta `/people/search` en
    // segundo plano para avisar de duplicados sin añadir ningún paso al alta.
    this.createForm.valueChanges
      .pipe(
        startWith(null),
        debounceTime(350),
        map(() => this.createForm.getRawValue()),
        map(({ document_type, document_number }) => ({
          document_type,
          document_number: document_number.replace(/[\s.\-_]/g, '').trim(),
        })),
        distinctUntilChanged(
          (a, b) =>
            a.document_type === b.document_type && a.document_number === b.document_number,
        ),
        switchMap((document) => {
          if (this.selectedPerson() || document.document_number.length < 4) {
            return of<{ items: PersonSearchHit[] }>({ items: [] });
          }
          return this.directory
            .searchPeople(document)
            .pipe(catchError(() => of({ items: [] })));
        }),
        takeUntilDestroyed(this.destroyRef),
      )
      .subscribe((response) => this.documentMatch.set(response.items[0] ?? null));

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
    this.documentMatch.set(null);
    this.selectedPerson.set(null);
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
    this.createError.set(null);
    this.documentMatch.set(null);
    this.selectedPerson.set(null);
  }

  /** Reutiliza la persona detectada: oculta su identidad y deja solo Ocupación. */
  protected useExistingPerson(): void {
    const match = this.documentMatch();
    if (!match) return;
    this.createError.set(null);
    this.selectedPerson.set(match);
    this.createForm.patchValue({
      first_names: match.first_names,
      last_names: match.last_names,
      document_type: match.document_type ?? 'V',
      document_number: match.document_number ?? '',
      phone: match.phone ?? '',
      email: match.email ?? '',
    });
    this.documentMatch.set(null);
  }

  protected undoUseExistingPerson(): void {
    this.createError.set(null);
    this.selectedPerson.set(null);
  }

  protected submitCreate(): void {
    if (this.createSubmitting()) return;
    this.createError.set(null);

    if (this.documentMatch()?.profiles.guardian) {
      this.createError.set(
        'Esta cédula ya pertenece a un representante. Abre su ficha o cancela el alta.',
      );
      return;
    }

    const raw = this.createForm.getRawValue();
    const existing = this.selectedPerson();
    if (!existing) {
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
    }

    const document = optionalDocumentPayload(raw);
    const request: CreateGuardianRequest = {
      ...(existing
        ? { person_id: existing.id }
        : {
            person: {
              first_names: raw.first_names.trim(),
              last_names: raw.last_names.trim(),
              document_type: document.document_type,
              document_number: document.document_number,
              phone: raw.phone.trim() || undefined,
              email: raw.email.trim() || undefined,
            },
          }),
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
