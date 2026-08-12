import { Component, DestroyRef, computed, inject, signal } from '@angular/core';
import { RouterLink } from '@angular/router';
import { takeUntilDestroyed } from '@angular/core/rxjs-interop';

import { SchedulingService } from '@features/scheduling/scheduling.service';
import { Page, ScheduleSlotResponse } from '@features/scheduling/scheduling.types';
import {
  dayOfWeekLabel,
  timeLabel,
} from '@features/scheduling/utils/scheduling-presentation';
import { TextInputComponent } from '@shared/text-input/text-input.component';

@Component({
  selector: 'stl-schedule-slots-list',
  imports: [RouterLink, TextInputComponent],
  templateUrl: './schedule-slots-list.component.html',
  styleUrl: './schedule-slots-list.component.scss',
})
export class ScheduleSlotsListComponent {
  private readonly scheduling = inject(SchedulingService);
  private readonly destroyRef = inject(DestroyRef);

  protected readonly items = signal<ScheduleSlotResponse[]>([]);
  protected readonly nextCursor = signal<string | null>(null);
  protected readonly loading = signal(false);
  protected readonly searchTerm = signal('');

  protected readonly hasMore = computed(() => this.nextCursor() !== null);
  protected readonly isEmpty = computed(() => this.items().length === 0 && !this.loading());
  protected readonly hasNoMatches = computed(
    () => this.searchTerm().trim().length > 0 && this.filtered().length === 0,
  );

  /** Filtra client-side por día, aula, sección y nombre del año escolar. */
  protected readonly filtered = computed(() => {
    const term = this.searchTerm().trim().toLowerCase();
    if (!term) {
      return this.items();
    }
    return this.items().filter((s) => {
      const day = dayOfWeekLabel(s.day_of_week);
      const classroom = s.classroom?.code ?? '';
      const section = s.course?.section ?? '';
      const sy = s.school_year?.name ?? '';
      return `${day} ${classroom} ${section} ${sy}`.toLowerCase().includes(term);
    });
  });

  constructor() {
    this.loadPage(null);
  }

  protected loadPage(cursor: string | null): void {
    this.loading.set(true);
    this.scheduling
      .listScheduleSlots(cursor === null ? undefined : { cursor })
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (page: Page<ScheduleSlotResponse>) => {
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

  protected slotLabel(s: ScheduleSlotResponse): string {
    return `${dayOfWeekLabel(s.day_of_week)} · ${timeLabel(s.starts_at)}–${timeLabel(s.ends_at)}`;
  }

  protected classroomLabel(s: ScheduleSlotResponse): string {
    return s.classroom?.code ?? 'Sin aula';
  }

  protected courseLabel(s: ScheduleSlotResponse): string {
    return s.course?.section ?? '—';
  }
}