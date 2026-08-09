import { Component, DestroyRef, ElementRef, ViewChild, computed, inject, signal } from '@angular/core';
import { RouterLink } from '@angular/router';
import { takeUntilDestroyed } from '@angular/core/rxjs-interop';

import { AcademicCalendarService } from '@features/academic-calendar/academic-calendar.service';
import {
  CreateSchoolYearRequest,
  Page,
  SchoolYearResponse,
} from '@features/academic-calendar/academic-calendar.types';

// =============================================================================
// SchoolYearsListComponent
// =============================================================================
// Listado paginado de años escolares con creación guiada por selector de año.
// El modal pre-rellena `code` y `name` a partir del año elegido (contrato VE,
// ADR-0007) y permite ajustar fechas y marcar como vigente.
// =============================================================================

interface LapsoPreview {
  readonly term_number: 1 | 2 | 3;
  readonly label: string;
  readonly start_date: string;
  readonly end_date: string;
}

@Component({
  selector: 'stl-school-years-list',
  imports: [RouterLink],
  templateUrl: './school-years-list.component.html',
  styleUrl: './school-years-list.component.scss',
})
export class SchoolYearsListComponent {
  @ViewChild('createDialog') private createDialogRef!: ElementRef<HTMLDialogElement>;

  private readonly academicCalendar = inject(AcademicCalendarService);
  private readonly destroyRef = inject(DestroyRef);

  protected readonly items = signal<SchoolYearResponse[]>([]);
  protected readonly nextCursor = signal<string | null>(null);
  protected readonly loading = signal(false);
  protected readonly submitting = signal(false);
  protected readonly errorMessage = signal<string | null>(null);

  protected readonly hasMore = computed(() => this.nextCursor() !== null);
  protected readonly isEmpty = computed(() => this.items().length === 0 && !this.loading());

  // ── Estado del formulario de creación ───────────────────────────────────

  /** Año natural de inicio seleccionado por el usuario (chips). */
  protected readonly selectedYear = signal<number>(defaultYearStart());
  /** Fechas editables (pre-cargadas con defaults VE). */
  protected readonly formStart = signal<string>('');
  protected readonly formEnd = signal<string>('');
  /** Forzar año vigente (override explícito). */
  protected readonly forceCurrent = signal<boolean>(false);

  /** Tres opciones de año: actual, +1, +2. */
  protected readonly yearOptions = computed<readonly number[]>(() => {
    const base = new Date().getFullYear();
    return [base, base + 1, base + 2];
  });

  /** Nombre y código derivados del año seleccionado. */
  protected readonly generatedName = computed(() =>
    `${this.selectedYear()}-${this.selectedYear() + 1}`,
  );
  protected readonly generatedCode = computed(() => `SY${this.selectedYear()}`);

  /** Defaults oficiales VE: 1 sep → 31 jul del año siguiente. */
  protected readonly defaultDates = computed(() => ({
    start: `${this.selectedYear()}-09-01`,
    end: `${this.selectedYear() + 1}-07-31`,
  }));

  /** Preview de los 3 lapsos que se crearán (basado en `formStart` / `formEnd`). */
  protected readonly lapsosPreview = computed<readonly LapsoPreview[]>(() => {
    const startYear = this.selectedYear();
    return [
      {
        term_number: 1,
        label: '1° Lapso',
        start_date: `${startYear}-09-01`,
        end_date: `${startYear}-12-15`,
      },
      {
        term_number: 2,
        label: '2° Lapso',
        start_date: `${startYear + 1}-01-05`,
        end_date: `${startYear + 1}-04-17`,
      },
      {
        term_number: 3,
        label: '3° Lapso',
        start_date: `${startYear + 1}-04-20`,
        end_date: `${startYear + 1}-07-31`,
      },
    ];
  });

  /** Año vigente según el rango actual (referencia informativa). */
  protected readonly willBeCurrent = computed(() => {
    const today = new Date().toISOString().slice(0, 10);
    return today >= this.formStart() && today <= this.formEnd();
  });

  constructor() {
    this.loadPage(null);
  }

  protected selectYear(year: number): void {
    this.selectedYear.set(year);
    this.applyDefaultDates();
  }

  protected applyDefaultDates(): void {
    const { start, end } = this.defaultDates();
    this.formStart.set(start);
    this.formEnd.set(end);
  }

  protected onStartChange(value: string): void {
    this.formStart.set(value);
  }

  protected onEndChange(value: string): void {
    this.formEnd.set(value);
  }

  protected toggleForceCurrent(checked: boolean): void {
    this.forceCurrent.set(checked);
  }

  protected openCreateDialog(): void {
    this.errorMessage.set(null);
    this.applyDefaultDates();
    this.forceCurrent.set(false);
    const dialog = this.createDialogRef.nativeElement;
    dialog.showModal();
  }

  protected closeCreateDialog(): void {
    const dialog = this.createDialogRef.nativeElement;
    dialog.close();
  }

  protected onDialogBackdropClick(event: MouseEvent): void {
    const dialog = this.createDialogRef.nativeElement;
    if (event.target === dialog) {
      dialog.close();
    }
  }

  protected onFormSubmit(event: Event): void {
    event.preventDefault();
    if (!this.formStart() || !this.formEnd()) {
      this.errorMessage.set('Las fechas son obligatorias.');
      return;
    }
    if (this.formStart() >= this.formEnd()) {
      this.errorMessage.set('La fecha de inicio debe ser anterior a la fecha de fin.');
      return;
    }
    const req: CreateSchoolYearRequest = {
      year_start: this.selectedYear(),
      start_date: this.formStart(),
      end_date: this.formEnd(),
      override_is_current: this.forceCurrent() ? true : null,
    };
    this.onCreateSubmit(req);
  }

  protected onCreateSubmit(req: CreateSchoolYearRequest): void {
    this.submitting.set(true);
    this.errorMessage.set(null);
    this.academicCalendar
      .createSchoolYear(req)
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (created) => {
          this.items.update((current) => [created, ...current]);
          this.submitting.set(false);
          this.closeCreateDialog();
        },
        error: (err) => {
          this.submitting.set(false);
          this.errorMessage.set(
            err?.error?.message ?? 'No se pudo crear el año escolar.',
          );
        },
      });
  }

  protected loadPage(cursor: string | null): void {
    this.loading.set(true);
    this.academicCalendar
      .listSchoolYears(cursor === null ? undefined : { cursor })
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (page: Page<SchoolYearResponse>) => {
          this.items.update((current) =>
            cursor === null ? page.items : [...current, ...page.items],
          );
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

  protected formatDateRange(start: string, end: string): string {
    const opts: Intl.DateTimeFormatOptions = {
      day: '2-digit',
      month: 'short',
      year: 'numeric',
    };
    const s = new Intl.DateTimeFormat('es-VE', opts).format(new Date(start));
    const e = new Intl.DateTimeFormat('es-VE', opts).format(new Date(end));
    return `${s} – ${e}`;
  }

  protected formatShortDate(value: string): string {
    const opts: Intl.DateTimeFormatOptions = {
      day: '2-digit',
      month: 'short',
      year: 'numeric',
    };
    return new Intl.DateTimeFormat('es-VE', opts).format(new Date(value));
  }
}

/**
 * Año de inicio sugerido para el selector. Si ya pasó julio (mes 7), se
 * sugiere el año siguiente — el año escolar VE arranca en septiembre.
 */
function defaultYearStart(): number {
  const now = new Date();
  return now.getMonth() >= 7 ? now.getFullYear() + 1 : now.getFullYear();
}
