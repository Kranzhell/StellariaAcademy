import { Component, DestroyRef, computed, inject, signal } from '@angular/core';
import { RouterLink } from '@angular/router';
import { takeUntilDestroyed } from '@angular/core/rxjs-interop';

import { GradingService } from '@features/grading/grading.service';
import { GradeResponse, Page } from '@features/grading/grading.types';
import {
  formatDateTime,
  formatGrade,
  qualitativeGradeLabel,
  qualitativeGradeTone,
  quantitativeGradeTone,
} from '@features/grading/utils/grading-presentation';
import { TextInputComponent } from '@shared/text-input/text-input.component';

@Component({
  selector: 'stl-grades-list',
  imports: [RouterLink, TextInputComponent],
  templateUrl: './grades-list.component.html',
  styleUrl: './grades-list.component.scss',
})
export class GradesListComponent {
  private readonly grading = inject(GradingService);
  private readonly destroyRef = inject(DestroyRef);

  protected readonly items = signal<GradeResponse[]>([]);
  protected readonly nextCursor = signal<string | null>(null);
  protected readonly loading = signal(false);
  protected readonly searchTerm = signal('');

  protected readonly hasMore = computed(() => this.nextCursor() !== null);
  protected readonly isEmpty = computed(() => this.items().length === 0 && !this.loading());
  protected readonly hasNoMatches = computed(
    () => this.searchTerm().trim().length > 0 && this.filtered().length === 0,
  );

  /** Filtra client-side sobre título de evaluación, observación y enrollment_id. */
  protected readonly filtered = computed(() => {
    const term = this.searchTerm().trim().toLowerCase();
    if (!term) {
      return this.items();
    }
    return this.items().filter((g) => {
      const title = g.evaluation?.title ?? '';
      const obs = g.observation ?? '';
      const haystack = `${title} ${obs}`.toLowerCase();
      return haystack.includes(term);
    });
  });

  protected readonly homeroomCount = computed(
    () => this.items().filter((g) => g.via_homeroom_view).length,
  );

  constructor() {
    this.loadPage(null);
  }

  protected loadPage(cursor: string | null): void {
    this.loading.set(true);
    this.grading
      .listGrades(cursor === null ? undefined : { cursor })
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (page: Page<GradeResponse>) => {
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

  protected gradeText(g: GradeResponse): string {
    return formatGrade(g.quantitative_grade, g.qualitative_grade);
  }

  protected gradeTone(g: GradeResponse): string {
    if (g.quantitative_grade) {
      return quantitativeGradeTone(g.quantitative_grade);
    }
    if (g.qualitative_grade) {
      return qualitativeGradeTone(g.qualitative_grade);
    }
    return 'bg-(--color-surface-sunken) text-(--color-text-muted)';
  }

  protected qualitativeLabel(letter: NonNullable<GradeResponse['qualitative_grade']>): string {
    return qualitativeGradeLabel(letter);
  }

  protected gradedAtLabel(g: GradeResponse): string {
    return formatDateTime(g.graded_at);
  }

  protected evaluationTitle(g: GradeResponse): string {
    return g.evaluation?.title ?? 'Sin evaluación asociada';
  }
}
