import { Component, DestroyRef, computed, inject, signal } from '@angular/core';
import { RouterLink } from '@angular/router';
import { takeUntilDestroyed } from '@angular/core/rxjs-interop';

import { DirectoryService } from '@features/directory/directory.service';
import { Page, PersonResponse } from '@features/directory/directory.types';
import { TextInputComponent } from '@shared/text-input/text-input.component';

// =============================================================================
// PeopleListComponent
// =============================================================================
// Listado paginado de personas (read-only en Iteracion 4). Carga la primera
// pagina al montar; soporta busqueda client-side (sobre los items ya
// cargados) y carga incremental via cursor (boton "Cargar mas"). No aplica
// filtros server-side: el backend aun no expone `?search=` y el volumen
// esperado es modesto.
// =============================================================================

@Component({
  selector: 'stl-people-list',
  imports: [RouterLink, TextInputComponent],
  templateUrl: './people-list.component.html',
  styleUrl: './people-list.component.scss',
})
export class PeopleListComponent {
  private readonly directory = inject(DirectoryService);
  private readonly destroyRef = inject(DestroyRef);

  protected readonly items = signal<PersonResponse[]>([]);
  protected readonly nextCursor = signal<string | null>(null);
  protected readonly loading = signal(false);
  protected readonly searchTerm = signal('');

  protected readonly hasMore = computed(() => this.nextCursor() !== null);
  protected readonly isEmpty = computed(() => this.items().length === 0 && !this.loading());
  protected readonly filtered = computed(() => {
    const term = this.searchTerm().trim().toLowerCase();
    if (!term) {
      return this.items();
    }
    return this.items().filter((p) => {
      const haystack = `${p.first_names} ${p.last_names} ${p.document_number ?? ''}`.toLowerCase();
      return haystack.includes(term);
    });
  });

  constructor() {
    this.loadPage(null);
  }

  protected loadPage(cursor: string | null): void {
    this.loading.set(true);
    this.directory
      .listPeople(cursor === null ? undefined : { cursor })
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (page: Page<PersonResponse>) => {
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

  protected onSearch(value: string): void {
    this.searchTerm.set(value);
  }
}