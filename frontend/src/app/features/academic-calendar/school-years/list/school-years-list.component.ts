import { Component, DestroyRef, computed, inject, signal } from '@angular/core';
import { RouterLink } from '@angular/router';
import { takeUntilDestroyed } from '@angular/core/rxjs-interop';

import { AcademicCalendarService } from '@features/academic-calendar/academic-calendar.service';
import { Page, SchoolYearResponse } from '@features/academic-calendar/academic-calendar.types';

// =============================================================================
// SchoolYearsListComponent
// =============================================================================
// Listado paginado de años escolares (read-only). Carga la primera pagina al
// montar y soporta carga incremental via cursor (boton "Cargar más").
// =============================================================================

@Component({
  selector: 'stl-school-years-list',
  imports: [RouterLink],
  templateUrl: './school-years-list.component.html',
  styleUrl: './school-years-list.component.scss',
})
export class SchoolYearsListComponent {
  private readonly academicCalendar = inject(AcademicCalendarService);
  private readonly destroyRef = inject(DestroyRef);

  protected readonly items = signal<SchoolYearResponse[]>([]);
  protected readonly nextCursor = signal<string | null>(null);
  protected readonly loading = signal(false);

  protected readonly hasMore = computed(() => this.nextCursor() !== null);
  protected readonly isEmpty = computed(() => this.items().length === 0 && !this.loading());

  constructor() {
    this.loadPage(null);
  }

  protected loadPage(cursor: string | null): void {
    this.loading.set(true);
    this.academicCalendar
      .listSchoolYears(cursor === null ? undefined : { cursor })
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (page: Page<SchoolYearResponse>) => {
          this.items.update((current) => cursor === null ? page.items : [...current, ...page.items]);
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
    const opts: Intl.DateTimeFormatOptions = { day: '2-digit', month: 'short', year: 'numeric' };
    const s = new Intl.DateTimeFormat('es-VE', opts).format(new Date(start));
    const e = new Intl.DateTimeFormat('es-VE', opts).format(new Date(end));
    return `${s} – ${e}`;
  }
}
