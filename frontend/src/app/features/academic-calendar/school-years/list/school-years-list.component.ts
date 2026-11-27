import { Component, DestroyRef, ElementRef, ViewChild, computed, inject, signal } from '@angular/core';
import { FormsModule } from '@angular/forms';
import { RouterLink } from '@angular/router';
import { takeUntilDestroyed } from '@angular/core/rxjs-interop';

import { getApiErrorMessage } from '@core/errors/api-error';
import { parseLocalDate } from '@core/utils/local-date';
import { Permission } from '@core/auth/permissions';
import { isStrictDateOrder } from '@core/validators/date.validators';
import { SessionService } from '@core/session/session.service';
import { AcademicCalendarService } from '@features/academic-calendar/academic-calendar.service';
import {
  CreateSchoolYearRequest,
  SCHOOL_YEAR_STATUS_LABEL,
  SchoolYearResponse,
} from '@features/academic-calendar/academic-calendar.types';
import { DateInputComponent } from '@shared/date-input/date-input.component';
import { OverlayHostService } from '@shared/overlay-host/overlay-host.service';
import { IconComponent } from '@shared/icon/icon.component';

// =============================================================================
// SchoolYearsListComponent
// =============================================================================
// Listado paginado (page/page_size) de años escolares con creación guiada por
// selector de año. El backend deriva `code`/`name` del año elegido y crea los
// 3 lapsos en la misma transacción; el modal solo previsualiza fechas.
// La tabla densa de escritorio muestra `open_terms/term_count` sin N+1.
// =============================================================================

interface LapsoPreview {
  readonly term_number: 1 | 2 | 3;
  readonly label: string;
  readonly start_date: string;
  readonly end_date: string;
}

const PAGE_SIZE = 12;

@Component({
  selector: 'stl-school-years-list',
  imports: [RouterLink, FormsModule, DateInputComponent, IconComponent],
  templateUrl: './school-years-list.component.html',
  styleUrl: './school-years-list.component.scss',
})
export class SchoolYearsListComponent {
  @ViewChild('createDialog') private createDialogRef!: ElementRef<HTMLDialogElement>;

  private readonly academicCalendar = inject(AcademicCalendarService);
  private readonly destroyRef = inject(DestroyRef);
  private readonly session = inject(SessionService);
  private readonly overlayHost = inject(OverlayHostService);

  protected readonly canManage = computed(() => this.session.can(Permission.AcademicCalendarManage));

  protected readonly items = signal<readonly SchoolYearResponse[]>([]);
  protected readonly page = signal(1);
  protected readonly totalPages = signal(1);
  protected readonly loading = signal(false);
  protected readonly loadError = signal<string | null>(null);
  protected readonly submitting = signal(false);
  protected readonly errorMessage = signal<string | null>(null);

  protected readonly isEmpty = computed(
    () => this.items().length === 0 && !this.loading() && !this.loadError(),
  );
  protected readonly canGoPrevious = computed(() => this.page() > 1 && !this.loading());
  protected readonly canGoNext = computed(() => this.page() < this.totalPages() && !this.loading());
  protected readonly statusLabel = SCHOOL_YEAR_STATUS_LABEL;

  /** Ventana de hasta 5 números de página alrededor de la actual. */
  protected readonly visiblePages = computed<readonly number[]>(() => {
    const total = this.totalPages();
    const current = this.page();
    const start = Math.max(1, Math.min(current - 2, Math.max(1, total - 4)));
    const end = Math.min(total, start + 4);
    const pages: number[] = [];
    for (let p = start; p <= end; p += 1) {
      pages.push(p);
    }
    return pages;
  });

  // ── Estado del formulario de creación ───────────────────────────────────

  /** Año natural de inicio seleccionado por el usuario (chips). */
  protected readonly selectedYear = signal<number>(defaultYearStart());
  /** Fechas editables (pre-cargadas con defaults VE). */
  protected readonly formStart = signal<string>('');
  protected readonly formEnd = signal<string>('');

  /** Tres opciones de año: actual, +1, +2. */
  protected readonly yearOptions = computed<readonly number[]>(() => {
    const base = new Date().getFullYear();
    return [base, base + 1, base + 2];
  });

  /** Código y nombre que generará el backend. */
  protected readonly generatedCode = computed(
    () => `${this.selectedYear()}-${this.selectedYear() + 1}`,
  );
  protected readonly generatedName = computed(
    () => `Año Escolar ${this.generatedCode()}`,
  );

  /** Defaults oficiales VE: 1 sep → 31 jul del año siguiente. */
  protected readonly defaultDates = computed(() => ({
    start: `${this.selectedYear()}-09-01`,
    end: `${this.selectedYear() + 1}-07-31`,
  }));

  /** Preview de los 3 lapsos que creará el backend. */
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
        start_date: `${startYear + 1}-01-07`,
        end_date: `${startYear + 1}-04-15`,
      },
      {
        term_number: 3,
        label: '3° Lapso',
        start_date: `${startYear + 1}-04-16`,
        end_date: `${startYear + 1}-07-15`,
      },
    ];
  });

  constructor() {
    this.loadPage(1);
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

  protected openCreateDialog(): void {
    this.errorMessage.set(null);
    this.applyDefaultDates();
    const dialog = this.createDialogRef.nativeElement;
    dialog.showModal();
    // El popover del calendario debe vivir en el mismo top-layer que el dialog.
    this.overlayHost.attachTo(dialog);
  }

  protected closeCreateDialog(): void {
    this.createDialogRef.nativeElement.close();
  }

  /** El evento `close` cubre también ESC y clicks en el backdrop. */
  protected onDialogClose(): void {
    this.overlayHost.restore();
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
    if (!isStrictDateOrder(this.formStart(), this.formEnd())) {
      this.errorMessage.set('La fecha de inicio no puede ser posterior a la de fin.');
      return;
    }
    const req: CreateSchoolYearRequest = {
      year_start: this.selectedYear(),
      start_date: this.formStart(),
      end_date: this.formEnd(),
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
          // El backend devuelve el año creado ya con sus conteos de lapsos.
          this.items.update((current) => [created, ...current]);
          this.submitting.set(false);
          this.closeCreateDialog();
        },
        error: (err) => {
          this.submitting.set(false);
          this.errorMessage.set(getApiErrorMessage(err, 'No se pudo crear el año escolar.'));
        },
      });
  }

  protected loadPage(page: number): void {
    this.loading.set(true);
    this.loadError.set(null);
    this.academicCalendar
      .listSchoolYears({ page, page_size: PAGE_SIZE })
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (result) => {
          this.items.set(result.items);
          this.page.set(result.page);
          this.totalPages.set(result.total_pages);
          this.loading.set(false);
        },
        error: (err) => {
          this.loadError.set(getApiErrorMessage(err, 'No se pudieron cargar los años escolares.'));
          this.loading.set(false);
        },
      });
  }

  protected retryLoad(): void {
    this.loadError.set(null);
    this.loadPage(1);
  }

  protected goToPage(page: number): void {
    if (page < 1 || page > this.totalPages() || page === this.page() || this.loading()) {
      return;
    }
    this.loadPage(page);
  }

  protected formatDateRange(start: string, end: string): string {
    const opts: Intl.DateTimeFormatOptions = {
      day: '2-digit',
      month: 'short',
      year: 'numeric',
    };
    const s = new Intl.DateTimeFormat('es-VE', opts).format(parseLocalDate(start));
    const e = new Intl.DateTimeFormat('es-VE', opts).format(parseLocalDate(end));
    return `${s} – ${e}`;
  }

  protected formatShortDate(value: string): string {
    const opts: Intl.DateTimeFormatOptions = {
      day: '2-digit',
      month: 'short',
      year: 'numeric',
    };
    return new Intl.DateTimeFormat('es-VE', opts).format(parseLocalDate(value));
  }

  /** «2 de 3 abiertos»; un año sin lapsos muestra «0 de 0». */
  protected termsLabel(row: SchoolYearResponse): string {
    return row.term_count === 0
      ? '0 de 0'
      : `${row.open_terms} de ${row.term_count} abiertos`;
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
