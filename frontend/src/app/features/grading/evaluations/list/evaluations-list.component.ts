import { Component, DestroyRef, computed, inject, signal } from '@angular/core';
import { RouterLink } from '@angular/router';
import { takeUntilDestroyed } from '@angular/core/rxjs-interop';

import { GradingService } from '@features/grading/grading.service';
import { EvaluationResponse, Page } from '@features/grading/grading.types';
import { evaluationStatusLabel, evaluationStatusTone, formatDate } from '@features/grading/utils/grading-presentation';
import { TextInputComponent } from '@shared/text-input/text-input.component';

@Component({
  selector: 'stl-evaluations-list',
  imports: [RouterLink, TextInputComponent],
  templateUrl: './evaluations-list.component.html',
  styleUrl: './evaluations-list.component.scss',
})
export class EvaluationsListComponent {
  private readonly grading = inject(GradingService);
  private readonly destroyRef = inject(DestroyRef);

  protected readonly items = signal<EvaluationResponse[]>([]);
  protected readonly nextCursor = signal<string | null>(null);
  protected readonly loading = signal(false);
  protected readonly searchTerm = signal('');

  protected readonly hasMore = computed(() => this.nextCursor() !== null);
  protected readonly isEmpty = computed(() => this.items().length === 0 && !this.loading());
  protected readonly hasNoMatches = computed(
    () => this.searchTerm().trim().length > 0 && this.filtered().length === 0,
  );
  protected readonly filtered = computed(() => {
    const term = this.searchTerm().trim().toLowerCase();
    if (!term) {
      return this.items();
    }
    return this.items().filter((e) => e.title.toLowerCase().includes(term));
  });

  constructor() {
    this.loadPage(null);
  }

  protected loadPage(cursor: string | null): void {
    this.loading.set(true);
    this.grading
      .listEvaluations(cursor === null ? undefined : { cursor })
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (page: Page<EvaluationResponse>) => {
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

  protected statusLabel(s: EvaluationResponse['status']): string {
    return evaluationStatusLabel(s);
  }

  protected statusTone(s: EvaluationResponse['status']): string {
    return evaluationStatusTone(s);
  }

  protected dueOnLabel(e: EvaluationResponse): string {
    return formatDate(e.due_on);
  }
}
