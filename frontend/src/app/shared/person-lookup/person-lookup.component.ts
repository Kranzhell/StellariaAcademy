import { DOCUMENT } from '@angular/common';
import {
  ChangeDetectionStrategy,
  Component,
  DestroyRef,
  computed,
  inject,
  input,
  output,
  signal,
} from '@angular/core';
import { FormControl, FormGroup, ReactiveFormsModule } from '@angular/forms';
import { RouterLink } from '@angular/router';
import { takeUntilDestroyed } from '@angular/core/rxjs-interop';
import { catchError, debounceTime, distinctUntilChanged, of } from 'rxjs';

import { getApiErrorMessage } from '@core/errors/api-error';
import {
  DocumentType,
  PersonSearchHit,
} from '@features/directory/directory.types';
import { DirectoryService } from '@features/directory/directory.service';
import { AlertComponent } from '@shared/alert/alert.component';
import { IconComponent } from '@shared/icon/icon.component';
import { SelectComponent, SelectOption } from '@shared/select/select.component';
import { SpinnerComponent } from '@shared/spinner/spinner.component';

// =============================================================================
// PersonLookupComponent
// =============================================================================
// Buscador de personas por cédula (V/E/P) reutilizable en las altas del
// directorio. Cuatro estados reales: Buscando en LAN, Persona encontrada
// reutilizable, No registrada aún y Error de conexión LAN (07 · sección 04 de
// `01 · Layout & Components`). El documento es OPCIONAL por defecto: sin él el
// componente queda en `idle` y el alta nueva continúa sin bloqueos (niños sin
// cédula). `documentRequired` solo cambia la presentación; quien exige el par
// tipo+número es el formulario padre (alta de empleado).
// =============================================================================

export type PersonLookupContext = 'student' | 'guardian' | 'employee';

type LookupState = 'idle' | 'searching' | 'found' | 'notFound' | 'error';

const DOCUMENT_OPTIONS: readonly SelectOption[] = [
  { value: 'V', label: 'V' },
  { value: 'E', label: 'E' },
  { value: 'P', label: 'P' },
];

/** Los fragmentos del documento no cuentan para la búsqueda. */
function stripDocument(raw: string): string {
  return raw.replace(/[\s.\-_]/g, '').trim();
}

@Component({
  selector: 'stl-person-lookup',
  imports: [
    ReactiveFormsModule,
    RouterLink,
    SelectComponent,
    IconComponent,
    SpinnerComponent,
    AlertComponent,
  ],
  changeDetection: ChangeDetectionStrategy.OnPush,
  template: `
    <div class="flex flex-col gap-2">
      <div class="flex items-start gap-2">
        <stl-select
          [inputId]="documentTypeId()"
          label="Tipo"
          [options]="documentOptions"
          [hideEmptyOption]="true"
          [formControl]="form.controls.documentType"
          class="min-w-[84px] shrink-0" />
        <div class="flex min-w-0 flex-1 flex-col gap-1.5">
          <label [for]="documentNumberId()" class="text-[13px] font-medium text-(--stl-ink)">
            Documento de identidad
            @if (documentRequired()) {
              <span aria-hidden="true" class="text-(--stl-danger)">*</span>
            } @else {
              <span class="font-normal text-(--stl-ink-muted)">(opcional)</span>
            }
          </label>
          <input
            [id]="documentNumberId()"
            type="text"
            inputmode="numeric"
            autocomplete="off"
            autocapitalize="characters"
            spellcheck="false"
            [disabled]="disabled()"
            placeholder="Ej. 14.820.310"
            class="stl-field-input tabular-nums"
            [formControl]="form.controls.documentNumber" />
        </div>
      </div>

      @if (state() === 'searching') {
        <p
          class="flex items-center gap-2 rounded-lg border border-(--stl-info-border) bg-(--stl-info-bg) px-3 py-2 text-[13px] text-(--stl-info)"
          role="status"
          aria-busy="true"
          data-testid="lookup-searching">
          <stl-spinner [size]="16" />
          Buscando en la red local…
        </p>
      } @else if (state() === 'found' && hit(); as person) {
        <div
          class="flex flex-col gap-3 rounded-lg border border-(--stl-border-subtle) bg-(--stl-card) p-4"
          data-testid="lookup-found">
          <div class="flex flex-wrap items-start justify-between gap-2">
            <div class="flex min-w-0 flex-col gap-0.5">
              <p class="truncate text-sm font-semibold text-(--stl-ink)">
                {{ person.first_names }} {{ person.last_names }}
              </p>
              <p class="text-xs tabular-nums text-(--stl-ink-muted)">
                {{ person.document_type }} · {{ person.document_number }}
              </p>
            </div>
            @if (alreadyRegistered(); as registered) {
              <div class="flex flex-wrap items-center gap-2">
                <span class="stl-badge stl-badge--status-published" data-testid="lookup-already">
                  {{ registered.label }}
                </span>
                <a
                  [routerLink]="registered.link"
                  class="inline-flex items-center gap-1 text-[13px] font-medium text-(--stl-accent-text) hover:underline">
                  Ver ficha
                  <stl-icon name="arrow_forward" class="text-sm" />
                </a>
              </div>
            }
          </div>

          @if (profileChips().length > 0) {
            <div class="flex flex-wrap gap-1.5" aria-label="Perfiles del plantel">
              @for (chip of profileChips(); track chip) {
                <span class="stl-badge stl-badge--status-draft">{{ chip }}</span>
              }
            </div>
          }

          @if (!alreadyRegistered()) {
            <button
              type="button"
              class="inline-flex min-h-11 w-fit items-center gap-1.5 rounded-lg border border-(--stl-border-strong) bg-(--stl-card) px-3 text-[13px] font-medium text-(--stl-ink) transition-colors hover:bg-(--stl-sunken)"
              (click)="reuse.emit(person!)">
              <stl-icon [name]="reuseIcon()" class="text-base" />
              {{ reuseLabel() }}
            </button>
          }
        </div>
      } @else if (state() === 'notFound') {
        <div
          class="flex flex-col items-start gap-2 rounded-lg border border-(--stl-info-border) bg-(--stl-info-bg) px-3 py-2"
          data-testid="lookup-not-found">
          <p class="text-[13px] font-medium text-(--stl-info)">No registrada aún</p>
          <p class="text-xs leading-relaxed text-(--stl-info)">
            No encontramos a esta persona en el plantel. Puedes continuar con el alta nueva.
          </p>
          <button
            type="button"
            class="inline-flex min-h-9 items-center gap-1.5 rounded-md border border-current px-2.5 text-xs font-semibold text-(--stl-info) transition-opacity hover:opacity-80"
            (click)="createNew.emit()">
            <stl-icon name="person_add" class="text-sm" />
            Continuar con datos nuevos
          </button>
        </div>
      } @else if (state() === 'error') {
        <stl-alert
          kind="danger"
          title="No se pudo consultar la red local"
          [message]="errorMessage() ?? 'No se pudo conectar con el servidor del colegio. Revisa la red local e inténtalo de nuevo.'"
          actionLabel="Reintentar"
          (action)="retry()" />
      }
    </div>
  `,
})
export class PersonLookupComponent {
  private readonly directory = inject(DirectoryService);
  private readonly document = inject(DOCUMENT);
  private readonly destroyRef = inject(DestroyRef);

  readonly context = input<PersonLookupContext>('student');
  readonly documentType = input<DocumentType>('V');
  readonly documentNumber = input('');
  readonly disabled = input(false);
  /** Muestra el documento como obligatorio (la validación la hace el padre). */
  readonly documentRequired = input(false);
  readonly excludePersonIds = input<readonly string[]>([]);
  /**
   * Opt-in del alta de representantes: si la persona ya tiene perfil de
   * representante, se muestra la ficha en lugar de permitir reutilizarla
   * (evita duplicados). Por defecto `false`: el vínculo desde estudiantes
   * sigue reutilizando por `guardian_id`.
   */
  readonly blockExistingGuardian = input(false);

  readonly reuse = output<PersonSearchHit>();
  readonly createNew = output<void>();
  /** Sincroniza el documento elegido con el formulario del padre. */
  readonly documentChange = output<{ document_type: DocumentType; document_number: string }>();

  protected readonly documentOptions = DOCUMENT_OPTIONS;
  protected readonly state = signal<LookupState>('idle');
  protected readonly hit = signal<PersonSearchHit | null>(null);
  protected readonly errorMessage = signal<string | null>(null);

  protected readonly documentTypeId = computed(() => `lookup-document-type-${this.context()}`);
  protected readonly documentNumberId = computed(() => `lookup-document-number-${this.context()}`);

  protected readonly form = new FormGroup({
    documentType: new FormControl<DocumentType>(this.documentType(), { nonNullable: true }),
    documentNumber: new FormControl(this.documentNumber(), { nonNullable: true }),
  });

  /** Ya tiene el perfil que está dando de alta: mostrar ficha, no reutilizar. */
  protected readonly alreadyRegistered = computed(() => {
    const person = this.hit();
    const context = this.context();
    if (!person) return null;
    if (context === 'student' && person.profiles.student) {
      return {
        label: `Ya es estudiante (${person.profiles.student.student_code ?? 'sin código'})`,
        link: `/directory/students/${person.profiles.student.id}`,
      };
    }
    if (context === 'employee' && person.profiles.employee) {
      return {
        label: 'Ya es empleado del plantel',
        link: `/directory/employees/${person.profiles.employee.id}`,
      };
    }
    if (
      context === 'guardian' &&
      this.blockExistingGuardian() &&
      person.profiles.guardian
    ) {
      return {
        label: 'Ya es representante',
        link: `/directory/guardians/${person.profiles.guardian.id}`,
      };
    }
    return null;
  });

  protected readonly profileChips = computed((): string[] => {
    const person = this.hit();
    if (!person) return [];
    const chips: string[] = [];
    if (person.profiles.student) {
      chips.push(`Estudiante ${person.profiles.student.student_code ?? ''}`.trim());
    }
    if (person.profiles.employee) {
      chips.push(`Empleado · ${person.profiles.employee.employee_type}`);
    }
    if (person.profiles.guardian) {
      chips.push(
        person.linked_students_count > 0
          ? `Representante · ${person.linked_students_count} estudiantes`
          : 'Representante',
      );
    }
    return chips;
  });

  protected readonly reuseLabel = computed(() => {
    if (this.context() !== 'guardian') return 'Reutilizar datos';
    // En el alta directa de representantes el botón confirma la persona
    // encontrada (aún sin perfil); en el vínculo desde estudiantes se mantiene
    // el texto histórico para no cambiar ese flujo.
    if (this.blockExistingGuardian()) return 'Usar esta persona';
    return this.hit()?.profiles.guardian
      ? 'Reutilizar como representante'
      : 'Vincular como representante';
  });

  protected readonly reuseIcon = computed(() =>
    this.context() === 'guardian' && !this.hit()?.profiles.guardian ? 'person_add' : 'how_to_reg',
  );

  constructor() {
    this.form.valueChanges
      .pipe(
        takeUntilDestroyed(),
        debounceTime(400),
        distinctUntilChanged((a, b) =>
          a.documentType === b.documentType && a.documentNumber === b.documentNumber,
        ),
      )
      .subscribe(() => {
        const value = this.form.getRawValue();
        this.documentChange.emit({
          document_type: value.documentType,
          document_number: value.documentNumber,
        });
        this.search();
      });
  }

  protected retry(): void {
    this.search();
  }

  private search(): void {
    if (this.disabled()) return;
    const raw = stripDocument(this.form.controls.documentNumber.value);
    if (raw.length < 4) {
      this.state.set('idle');
      this.hit.set(null);
      return;
    }

    const documentType = this.form.controls.documentType.value;
    this.state.set('searching');
    this.errorMessage.set(null);

    this.directory
      .searchPeople({ document_type: documentType, document_number: raw })
      .pipe(
        takeUntilDestroyed(this.destroyRef),
        catchError((err) => {
          this.state.set('error');
          this.errorMessage.set(getApiErrorMessage(err, 'Error de conexión con la red local.'));
          return of(null);
        }),
      )
      .subscribe((response) => {
        if (!response) return;
        const excluded = new Set(this.excludePersonIds());
        const person = response.items.find((item) => !excluded.has(item.id)) ?? null;
        if (person) {
          this.hit.set(person);
          this.state.set('found');
        } else {
          this.hit.set(null);
          this.state.set('notFound');
        }
      });
  }

  /** Enfoca el campo de documento (lo usa el wizard al validar el paso). */
  focus(): void {
    this.document
      .querySelector<HTMLElement>(`#${this.documentNumberId()}`)
      ?.focus();
  }
}
