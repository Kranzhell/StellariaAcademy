import {
  ChangeDetectionStrategy,
  Component,
  DestroyRef,
  forwardRef,
  inject,
  input,
  signal,
} from '@angular/core';
import { ControlValueAccessor, FormControl, NG_VALUE_ACCESSOR, ReactiveFormsModule } from '@angular/forms';
import { takeUntilDestroyed } from '@angular/core/rxjs-interop';
import { catchError, debounceTime, distinctUntilChanged, of } from 'rxjs';

import { getApiErrorMessage } from '@core/errors/api-error';
import { DirectoryService } from '@features/directory/directory.service';
import { StudentResponse } from '@features/directory/directory.types';
import { Page } from '@features/enrollment/enrollment.types';
import { IconComponent } from '@shared/icon/icon.component';
import { SpinnerComponent } from '@shared/spinner/spinner.component';

// =============================================================================
// StudentPickerComponent
// =============================================================================
// Buscador ligero de estudiantes para el alta de matrículas. A diferencia de
// <stl-person-lookup> NO consulta /people/search (que exige cédula y bloquea a
// quien ya es estudiante): llama a GET /students?q= y encuentra por nombre,
// apellido, código EST-#### o documento. Los niños sin cédula aparecen igual.
//
// Expone ControlValueAccessor para enchufarse directamente al control
// `student_id` del formulario de matrícula. Accesible: combobox con listbox,
// navegación por flechas/Enter/Escape y estados de carga/vacío/error LAN.
// =============================================================================

type PickerState = 'idle' | 'searching' | 'results' | 'empty' | 'error';

const PICKER_DEBOUNCE_MS = 350;
const PICKER_PAGE_SIZE = 10;
const MIN_QUERY_LENGTH = 2;

@Component({
  selector: 'stl-student-picker',
  imports: [ReactiveFormsModule, IconComponent, SpinnerComponent],
  changeDetection: ChangeDetectionStrategy.OnPush,
  providers: [
    {
      provide: NG_VALUE_ACCESSOR,
      useExisting: forwardRef(() => StudentPickerComponent),
      multi: true,
    },
  ],
  template: `
    <div class="flex flex-col gap-1.5">
      <label [for]="inputId()" class="text-sm font-medium text-(--stl-ink)">
        {{ label() }}
        @if (required()) {
          <span aria-hidden="true" class="text-(--stl-danger)">*</span>
        }
      </label>

      <div class="relative">
        <stl-icon
          name="person_search"
          class="pointer-events-none absolute start-3 top-1/2 -translate-y-1/2 text-base text-(--stl-ink-muted)" />
        <input
          [id]="inputId()"
          type="text"
          role="combobox"
          autocomplete="off"
          spellcheck="false"
          [attr.aria-label]="label()"
          [attr.aria-expanded]="open()"
          [attr.aria-controls]="listboxId()"
          [attr.aria-activedescendant]="activeDescendant()"
          [attr.aria-invalid]="invalid() ? 'true' : null"
          aria-autocomplete="list"
          [placeholder]="placeholder()"
          [attr.disabled]="disabledControl() ? '' : null"
          [formControl]="searchControl"
          (focus)="onFocus($event)"
          (blur)="onBlur()"
          (keydown)="onKeydown($event)"
          class="stl-field-input w-full min-h-11 rounded-lg border border-(--stl-border-subtle) bg-(--stl-card) py-2.5 ps-10 pe-3 text-sm text-(--stl-ink) focus:outline-none focus:ring-2 focus:ring-(--stl-accent-solid) disabled:opacity-50 aria-[invalid=true]:border-(--stl-danger-solid)" />
      </div>

      <p class="text-xs text-(--stl-ink-muted)">
        Busca por nombre, apellido, código <span class="tabular-nums">EST-####</span> o cédula.
      </p>

      @if (open()) {
        @if (state() === 'searching') {
          <p
            data-testid="picker-searching"
            role="status"
            aria-busy="true"
            class="flex items-center gap-2 rounded-lg border border-(--stl-info-border) bg-(--stl-info-bg) px-3 py-2 text-[13px] text-(--stl-info)">
            <stl-spinner [size]="16" />
            Buscando en la red local…
          </p>
        } @else if (state() === 'error') {
          <div
            data-testid="picker-error"
            role="alert"
            class="flex flex-col items-start gap-2 rounded-lg border border-(--stl-danger-border-token) bg-(--stl-danger-bg) px-3 py-2 text-[13px] text-(--stl-danger)">
            <p class="flex items-center gap-2 font-medium">
              <stl-icon name="error" class="text-base shrink-0" />
              No se pudo consultar el servidor del colegio
            </p>
            <p class="leading-snug">{{ errorMessage() }}</p>
            <button
              type="button"
              (click)="retry()"
              class="inline-flex min-h-9 items-center gap-1.5 rounded-md border border-current px-2.5 text-xs font-semibold transition-opacity hover:opacity-80">
              <stl-icon name="refresh" class="text-sm" />
              Reintentar
            </button>
          </div>
        } @else if (state() === 'empty') {
          <div
            data-testid="picker-empty"
            class="flex flex-col items-start gap-1 rounded-lg border border-(--stl-border-subtle) bg-(--stl-card) px-3 py-2 text-[13px] text-(--stl-ink-muted)">
            <p class="flex items-center gap-2 font-medium text-(--stl-ink)">
              <stl-icon name="search_off" class="text-base" />
              Sin coincidencias
            </p>
            <p>Escribe más para afinar la búsqueda o revisa el código <span class="tabular-nums">EST-####</span>.</p>
          </div>
        } @else if (state() === 'results') {
          <ul
            [id]="listboxId()"
            role="listbox"
            aria-label="Estudiantes encontrados"
            data-testid="picker-listbox"
            class="stl-picker-list max-h-52 overflow-y-auto overscroll-contain rounded-lg border border-(--stl-border-subtle) bg-(--stl-card) py-1 shadow-sm">
            @for (student of results(); track student.id; let i = $index) {
              <li
                [id]="optionId(i)"
                role="option"
                [attr.aria-selected]="i === activeIndex() ? 'true' : 'false'"
                [class.stl-picker-option--active]="i === activeIndex()"
                data-testid="picker-option"
                class="stl-picker-option flex cursor-pointer flex-col gap-0.5 px-3 py-2 text-sm text-(--stl-ink)"
                (mousedown)="$event.preventDefault()"
                (click)="select(student)">
                <span class="flex flex-wrap items-center gap-x-2 gap-y-0.5">
                  <span
                    data-testid="picker-option-code"
                    class="text-xs tabular-nums text-(--stl-accent-text)">
                    {{ optionCode(student) }}
                  </span>
                  <span class="font-medium">{{ optionName(student) }}</span>
                </span>
                <span
                  data-testid="picker-option-document"
                  class="text-xs tabular-nums text-(--stl-ink-muted)">
                  {{ optionDocument(student) }}
                </span>
              </li>
            }
          </ul>
        }
      }
    </div>
  `,
  styles: `
    .stl-picker-list {
      scrollbar-color: var(--stl-border-strong) var(--stl-sunken);
    }
    .stl-picker-option:hover,
    .stl-picker-option--active {
      background-color: var(--stl-sunken);
    }
    .stl-picker-option[aria-selected='true'] {
      box-shadow: inset 3px 0 0 var(--stl-accent-solid);
    }
  `,
})
export class StudentPickerComponent implements ControlValueAccessor {
  private readonly directory = inject(DirectoryService);
  private readonly destroyRef = inject(DestroyRef);

  readonly inputId = input('student-picker');
  readonly label = input('Estudiante');
  readonly placeholder = input('Nombre, apellido, EST-#### o cédula');
  readonly required = input(false);
  readonly invalid = input(false);

  protected readonly searchControl = new FormControl('', { nonNullable: true });
  protected readonly state = signal<PickerState>('idle');
  protected readonly results = signal<StudentResponse[]>([]);
  protected readonly errorMessage = signal<string | null>(null);
  protected readonly open = signal(false);
  protected readonly activeIndex = signal(-1);
  protected readonly disabledControl = signal(false);
  protected readonly selected = signal<StudentResponse | null>(null);

  protected readonly listboxId = () => `${this.inputId()}-listbox`;
  protected readonly optionId = (index: number) => `${this.inputId()}-option-${index}`;
  protected readonly activeDescendant = () => {
    const index = this.activeIndex();
    return index >= 0 && this.open() ? this.optionId(index) : null;
  };

  private value = '';
  private requestId = 0;
  private onChange: (value: string) => void = () => {};
  private onTouched: () => void = () => {};

  constructor() {
    this.searchControl.valueChanges
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe((raw) => {
        // Si el usuario edita la etiqueta del estudiante ya elegido, la
        // selección deja de ser válida y el formulario queda sin id.
        const current = this.selected();
        if (current && raw !== this.optionLabel(current)) {
          this.clearSelection();
        }
      });

    this.searchControl.valueChanges
      .pipe(
        debounceTime(PICKER_DEBOUNCE_MS),
        distinctUntilChanged(),
        takeUntilDestroyed(this.destroyRef),
      )
      .subscribe((raw) => this.search(raw.trim()));
  }

  // ── ControlValueAccessor ──────────────────────────────────────────

  writeValue(value: string | null): void {
    const id = value ?? '';
    this.value = id;
    if (!id) {
      this.clearSelection();
      this.searchControl.setValue('', { emitEvent: false });
      this.state.set('idle');
      this.results.set([]);
      this.open.set(false);
      this.errorMessage.set(null);
    }
  }

  registerOnChange(fn: (value: string) => void): void {
    this.onChange = fn;
  }

  registerOnTouched(fn: () => void): void {
    this.onTouched = fn;
  }

  setDisabledState(isDisabled: boolean): void {
    this.disabledControl.set(isDisabled);
  }

  // ── Interacción ───────────────────────────────────────────────────

  protected onFocus(event: FocusEvent): void {
    if (this.disabledControl()) return;
    this.open.set(true);
    // Con una selección previa, el texto visible es la etiqueta del alumno:
    // seleccionarlo permite que el primer carácter tecleado la reemplace.
    (event.target as HTMLInputElement).select();
  }

  protected onBlur(): void {
    this.onTouched();
    this.open.set(false);
    this.activeIndex.set(-1);
  }

  protected onKeydown(event: KeyboardEvent): void {
    switch (event.key) {
      case 'ArrowDown':
        event.preventDefault();
        this.moveActive(1);
        break;
      case 'ArrowUp':
        event.preventDefault();
        this.moveActive(-1);
        break;
      case 'Enter': {
        const index = this.activeIndex();
        if (this.open() && index >= 0 && this.results()[index]) {
          event.preventDefault();
          this.select(this.results()[index]);
        }
        break;
      }
      case 'Escape':
        if (this.open()) {
          event.preventDefault();
          this.open.set(false);
          this.activeIndex.set(-1);
        }
        break;
      default:
        break;
    }
  }

  protected retry(): void {
    this.search(this.searchControl.value.trim());
  }

  protected select(student: StudentResponse): void {
    this.selected.set(student);
    this.value = student.id;
    this.searchControl.setValue(this.optionLabel(student), { emitEvent: false });
    this.open.set(false);
    this.activeIndex.set(-1);
    this.state.set('idle');
    this.results.set([]);
    this.onChange(this.value);
    this.onTouched();
  }

  protected optionCode(student: StudentResponse): string {
    return student.student_code || 'sin código';
  }

  protected optionName(student: StudentResponse): string {
    return `${student.person.last_names}, ${student.person.first_names}`;
  }

  protected optionDocument(student: StudentResponse): string {
    const number = student.person.document_number;
    if (!number) return 'sin documento';
    const type = student.person.document_type ?? '';
    return type ? `${type} · ${number}` : number;
  }

  private optionLabel(student: StudentResponse): string {
    return `${this.optionCode(student)} · ${this.optionName(student)}`;
  }

  private clearSelection(): void {
    if (this.value) {
      this.value = '';
      this.onChange('');
    }
    this.selected.set(null);
  }

  private moveActive(delta: number): void {
    const rows = this.results();
    if (!this.open() || rows.length === 0) return;
    const current = this.activeIndex();
    const next = Math.min(rows.length - 1, Math.max(0, current + delta));
    this.activeIndex.set(next);
  }

  private search(query: string): void {
    if (this.disabledControl()) return;
    const requestId = ++this.requestId;

    if (query.length < MIN_QUERY_LENGTH) {
      this.results.set([]);
      this.state.set('idle');
      this.activeIndex.set(-1);
      this.errorMessage.set(null);
      return;
    }

    this.open.set(true);
    this.state.set('searching');
    this.errorMessage.set(null);
    this.activeIndex.set(-1);

    this.directory
      .listStudents({ q: query, page: 1, page_size: PICKER_PAGE_SIZE })
      .pipe(
        takeUntilDestroyed(this.destroyRef),
        catchError((err) => {
          if (requestId !== this.requestId) return of<Page<StudentResponse> | null>(null);
          this.state.set('error');
          this.errorMessage.set(
            getApiErrorMessage(
              err,
              'No se pudo conectar con el servidor del colegio. Revisa la red local e inténtalo de nuevo.',
            ),
          );
          return of<Page<StudentResponse> | null>(null);
        }),
      )
      .subscribe((page) => {
        if (!page || requestId !== this.requestId) return;
        this.results.set(page.items);
        this.state.set(page.items.length > 0 ? 'results' : 'empty');
        this.activeIndex.set(page.items.length > 0 ? 0 : -1);
      });
  }
}
