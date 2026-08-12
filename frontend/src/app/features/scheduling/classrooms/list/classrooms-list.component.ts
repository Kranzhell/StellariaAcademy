import { Component, DestroyRef, computed, inject, signal } from '@angular/core';
import { RouterLink } from '@angular/router';
import { takeUntilDestroyed } from '@angular/core/rxjs-interop';

import { SchedulingService } from '@features/scheduling/scheduling.service';
import { ClassroomResponse, Page } from '@features/scheduling/scheduling.types';
import { TextInputComponent } from '@shared/text-input/text-input.component';

@Component({
  selector: 'stl-classrooms-list',
  imports: [RouterLink, TextInputComponent],
  templateUrl: './classrooms-list.component.html',
  styleUrl: './classrooms-list.component.scss',
})
export class ClassroomsListComponent {
  private readonly scheduling = inject(SchedulingService);
  private readonly destroyRef = inject(DestroyRef);

  protected readonly items = signal<ClassroomResponse[]>([]);
  protected readonly nextCursor = signal<string | null>(null);
  protected readonly loading = signal(false);
  protected readonly searchTerm = signal('');

  protected readonly hasMore = computed(() => this.nextCursor() !== null);
  protected readonly isEmpty = computed(() => this.items().length === 0 && !this.loading());
  protected readonly hasNoMatches = computed(
    () => this.searchTerm().trim().length > 0 && this.filtered().length === 0,
  );

  /** Filtra client-side por código y nombre. */
  protected readonly filtered = computed(() => {
    const term = this.searchTerm().trim().toLowerCase();
    if (!term) {
      return this.items();
    }
    return this.items().filter((c) => {
      const code = c.code ?? '';
      const name = c.name ?? '';
      return `${code} ${name}`.toLowerCase().includes(term);
    });
  });

  constructor() {
    this.loadPage(null);
  }

  protected loadPage(cursor: string | null): void {
    this.loading.set(true);
    this.scheduling
      .listClassrooms(cursor === null ? undefined : { cursor })
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (page: Page<ClassroomResponse>) => {
          this.items.update((current) => (cursor === null ? page.items : [...current, ...page.items]));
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

  protected clearSearch(): void {
    this.searchTerm.set('');
  }

  protected capacityLabel(c: ClassroomResponse): string {
    return c.capacity !== null && c.capacity !== undefined ? `${c.capacity} puestos` : 'Sin capacidad definida';
  }
}