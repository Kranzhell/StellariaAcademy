import { Component, DestroyRef, computed, inject, signal } from '@angular/core';
import { RouterLink } from '@angular/router';
import { takeUntilDestroyed } from '@angular/core/rxjs-interop';

import { AcademicCalendarService } from '@features/academic-calendar/academic-calendar.service';
import {
  AcademicLevelResponse,
  AcademicStage,
  GRADING_SCALE_LABEL,
  Page,
  STAGE_LABEL,
} from '@features/academic-calendar/academic-calendar.types';

// =============================================================================
// AcademicLevelsListComponent
// =============================================================================
// Listado read-only de los niveles académicos canónicos. Los niveles se siembran
// en el seed de la migración y no se crean desde el frontend. La lista se
// agrupa por etapa (Preescolar / Primaria / Bachillerato) según ADR-0007.
// =============================================================================

interface StageGroup {
  stage: AcademicStage;
  label: string;
  items: AcademicLevelResponse[];
}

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

  /** Agrupa los niveles por etapa, en el orden pedagógico (Preescolar → Primaria → Bachillerato). */
  protected readonly groups = computed<readonly StageGroup[]>(() => {
    const items = this.items();
    const order: readonly AcademicStage[] = ['preschool', 'primary', 'high_school'];
    return order
      .map((stage) => ({
        stage,
        label: STAGE_LABEL[stage],
        items: items
          .filter((l) => l.stage === stage)
          .sort((a, b) => a.level_number - b.level_number),
      }))
      .filter((g) => g.items.length > 0);
  });

  protected readonly stageLabel = STAGE_LABEL;
  protected readonly gradingScaleLabel = GRADING_SCALE_LABEL;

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
          this.items.update((current) =>
            cursor === null ? page.items : [...current, ...page.items],
          );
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
