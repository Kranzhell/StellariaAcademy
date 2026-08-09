import { Component, DestroyRef, Input, inject, signal } from '@angular/core';
import { RouterLink } from '@angular/router';
import { takeUntilDestroyed } from '@angular/core/rxjs-interop';

import { AcademicCalendarService } from '@features/academic-calendar/academic-calendar.service';
import {
  AcademicLevelResponse,
  GRADING_SCALE_LABEL,
  STAGE_LABEL,
} from '@features/academic-calendar/academic-calendar.types';

// =============================================================================
// AcademicLevelDetailComponent
// =============================================================================
// Vista de lectura de un nivel académico. Resuelve la `id` via
// `withComponentInputBinding`.
// =============================================================================

@Component({
  selector: 'stl-academic-level-detail',
  imports: [RouterLink],
  templateUrl: './academic-level-detail.component.html',
  styleUrl: './academic-level-detail.component.scss',
})
export class AcademicLevelDetailComponent {
  @Input() id = '';

  private readonly academicCalendar = inject(AcademicCalendarService);
  private readonly destroyRef = inject(DestroyRef);

  protected readonly level = signal<AcademicLevelResponse | null>(null);
  protected readonly loading = signal(false);

  protected readonly stageLabel = STAGE_LABEL;
  protected readonly gradingScaleLabel = GRADING_SCALE_LABEL;

  constructor() {
    if (this.id) {
      this.load(this.id);
    }
  }

  ngOnChanges(): void {
    if (this.id && this.level()?.id !== this.id) {
      this.load(this.id);
    }
  }

  private load(id: string): void {
    this.loading.set(true);
    this.academicCalendar
      .getAcademicLevel(id)
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (l) => {
          this.level.set(l);
          this.loading.set(false);
        },
        error: () => {
          this.loading.set(false);
        },
      });
  }
}
