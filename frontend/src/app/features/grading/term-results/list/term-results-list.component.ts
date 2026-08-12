import { Component, DestroyRef, computed, inject, signal } from '@angular/core';
import { RouterLink } from '@angular/router';
import { takeUntilDestroyed } from '@angular/core/rxjs-interop';

import { GradingService } from '@features/grading/grading.service';
import { Page, TermResultResponse } from '@features/grading/grading.types';
import {
  formatDateTime,
  formatGrade,
  qualitativeGradeTone,
  quantitativeGradeTone,
} from '@features/grading/utils/grading-presentation';
import { TextInputComponent } from '@shared/text-input/text-input.component';

@Component({
  selector: 'stl-term-results-list',
  imports: [RouterLink, TextInputComponent],
  templateUrl: './term-results-list.component.html',
  styleUrl: './term-results-list.component.scss',
})
export class TermResultsListComponent {
  private readonly grading = inject(GradingService);
  private readonly destroyRef = inject(DestroyRef);

  protected readonly items = signal<TermResultResponse[]>([]);
  protected readonly nextCursor = signal<string | null>(null);
  protected readonly loading = signal(false);
  protected readonly searchTerm = signal('');

  protected readonly hasMore = computed(() => this.nextCursor() !== null);
  protected readonly isEmpty = computed(() => this.items().length === 0 && !this.loading());
  protected readonly hasNoMatches = computed(
    () => this.searchTerm().trim().length > 0 && this.filtered().length === 0,
  );

  /** Filtra client-side sobre el número y nombre del lapso. */
  protected readonly filtered = computed(() => {
    const term = this.searchTerm().trim().toLowerCase();
    if (!term) {
      return this.items();
    }
    return this.items().filter((r) => {
      const name = r.term?.name ?? '';
      const number = r.term?.term_number != null ? String(r.term.term_number) : '';
      const haystack = `${name} ${number}`.toLowerCase();
      return haystack.includes(term);
    });
  });

  constructor() {
    this.loadPage(null);
  }

  protected loadPage(cursor: string | null): void {
    this.loading.set(true);
    this.grading
      .listTermResults(cursor === null ? undefined : { cursor })
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (page: Page<TermResultResponse>) => {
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

  protected gradeText(r: TermResultResponse): string {
    return formatGrade(r.quantitative_final, r.qualitative_final);
  }

  protected gradeTone(r: TermResultResponse): string {
    if (r.quantitative_final) {
      return quantitativeGradeTone(r.quantitative_final);
    }
    if (r.qualitative_final) {
      return qualitativeGradeTone(r.qualitative_final);
    }
    return 'bg-(--color-surface-sunken) text-(--color-text-muted)';
  }

  protected calculatedLabel(r: TermResultResponse): string {
    return formatDateTime(r.calculated_at);
  }

  protected termLabel(r: TermResultResponse): string {
    if (!r.term) return 'Sin lapso';
    const name = r.term.name ?? '';
    return name ? `Lapso ${r.term.term_number} · ${name}` : `Lapso ${r.term.term_number}`;
  }
}
