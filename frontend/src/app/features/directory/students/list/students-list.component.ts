import { Component, DestroyRef, computed, inject, signal } from '@angular/core';
import { RouterLink } from '@angular/router';
import { takeUntilDestroyed } from '@angular/core/rxjs-interop';

import { DirectoryService } from '@features/directory/directory.service';
import { Page, StudentResponse } from '@features/directory/directory.types';
import { TextInputComponent } from '@shared/text-input/text-input.component';

@Component({
  selector: 'stl-students-list',
  imports: [RouterLink, TextInputComponent],
  templateUrl: './students-list.component.html',
  styleUrl: './students-list.component.scss',
})
export class StudentsListComponent {
  private readonly directory = inject(DirectoryService);
  private readonly destroyRef = inject(DestroyRef);

  protected readonly items = signal<StudentResponse[]>([]);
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
    return this.items().filter((s) => {
      const haystack = `${s.person.first_names} ${s.person.last_names} ${s.student_code ?? ''}`.toLowerCase();
      return haystack.includes(term);
    });
  });

  constructor() {
    this.loadPage(null);
  }

  protected loadPage(cursor: string | null): void {
    this.loading.set(true);
    this.directory
      .listStudents(cursor === null ? undefined : { cursor })
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (page: Page<StudentResponse>) => {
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