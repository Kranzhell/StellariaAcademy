import { Component, DestroyRef, computed, inject, signal } from '@angular/core';
import { RouterLink } from '@angular/router';
import { takeUntilDestroyed } from '@angular/core/rxjs-interop';

import { DirectoryService } from '@features/directory/directory.service';
import { EmployeeResponse, Page } from '@features/directory/directory.types';
import { TextInputComponent } from '@shared/text-input/text-input.component';

// =============================================================================
// EmployeesListComponent
// =============================================================================
// Listado paginado de empleados (read-only en Iteracion 4). Filtra por
// `employee_type` via chips de seleccion unica (teacher / administrative /
// director / coordinator). Busqueda client-side sobre los items cargados.
// =============================================================================

@Component({
  selector: 'stl-employees-list',
  imports: [RouterLink, TextInputComponent],
  templateUrl: './employees-list.component.html',
  styleUrl: './employees-list.component.scss',
})
export class EmployeesListComponent {
  private readonly directory = inject(DirectoryService);
  private readonly destroyRef = inject(DestroyRef);

  protected readonly employeeTypes: ReadonlyArray<{ value: string; label: string }> = [
    { value: 'teacher', label: 'Docentes' },
    { value: 'administrative', label: 'Administrativos' },
    { value: 'director', label: 'Directores' },
    { value: 'coordinator', label: 'Coordinadores' },
  ];

  protected readonly items = signal<EmployeeResponse[]>([]);
  protected readonly nextCursor = signal<string | null>(null);
  protected readonly loading = signal(false);
  protected readonly employeeType = signal<string | null>(null);
  protected readonly searchTerm = signal('');

  protected readonly hasMore = computed(() => this.nextCursor() !== null);
  protected readonly isEmpty = computed(() => this.items().length === 0 && !this.loading());

  protected readonly filtered = computed(() => {
    const term = this.searchTerm().trim().toLowerCase();
    if (!term) {
      return this.items();
    }
    return this.items().filter((e) => {
      const haystack = `${e.person.first_names} ${e.person.last_names} ${e.employee_code ?? ''}`.toLowerCase();
      return haystack.includes(term);
    });
  });

  constructor() {
    this.loadPage(null);
  }

  protected selectType(value: string | null): void {
    this.employeeType.set(value);
    this.items.set([]);
    this.nextCursor.set(null);
    this.loadPage(null);
  }

  protected loadPage(cursor: string | null): void {
    this.loading.set(true);
    const params = cursor === null
      ? (this.employeeType() ? { employee_type: this.employeeType()! } : undefined)
      : { cursor, ...(this.employeeType() ? { employee_type: this.employeeType()! } : {}) };
    this.directory
      .listEmployees(params)
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (page: Page<EmployeeResponse>) => {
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