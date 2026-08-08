import { Component, DestroyRef, computed, inject, signal } from '@angular/core';
import { RouterLink } from '@angular/router';
import { takeUntilDestroyed } from '@angular/core/rxjs-interop';

import { AcademicCalendarService } from '@features/academic-calendar/academic-calendar.service';
import { AcademicLevelResponse, Page } from '@features/academic-calendar/academic-calendar.types';

// =============================================================================
// AcademicLevelsListComponent
// =============================================================================
// Listado paginado de niveles académicos (read-only). Carga la primera pagina
// al montar y soporta carga incremental via cursor (boton "Cargar más").
// =============================================================================

@Component({
  selector: 'stl-academic-levels-list',
  imports: [RouterLink],
  templateUrl: './academic-levels-list.component.html',
  styleUrl: './academic-levels-list.component.scss',
})
export class AcademicLevelsListComponent {
  private readonly academicCalendar = inject(AcademicCalendarService);
  private readonly destroyRef = inject(DestroyRef);

  protected readonly items = signal<AcademicLevelResponse[]>([]);
  protected readonly nextCursor = signal<string | null>(null);
  protected readonly loading = signal(false);

  protected readonly hasMore = computed(() => this.nextCursor() !== null);
  protected readonly isEmpty = computed(() => this.items().length === 0 && !this.loading());
  protected readonly sorted = computed(() =>
    [...this.items()].sort((a, b) => a.level_number - b.level_number),
  );

  constructor() {
    this.loadPage(null);
  }

  protected loadPage(cursor: string | null): void {
    this.loading.set(true);
    this.academicCalendar
      .listAcademicLevels(cursor === null ? undefined : { cursor })
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (page: Page<AcademicLevelResponse>) => {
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
}
