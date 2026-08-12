import { Component, DestroyRef, effect, inject, input, signal } from '@angular/core';
import { RouterLink } from '@angular/router';
import { takeUntilDestroyed } from '@angular/core/rxjs-interop';

import { SchedulingService } from '@features/scheduling/scheduling.service';
import { ScheduleSlotResponse } from '@features/scheduling/scheduling.types';
import {
  dayOfWeekLabel,
  formatDateTime,
  timeLabel,
} from '@features/scheduling/utils/scheduling-presentation';

@Component({
  selector: 'stl-schedule-slot-detail',
  imports: [RouterLink],
  templateUrl: './schedule-slot-detail.component.html',
  styleUrl: './schedule-slot-detail.component.scss',
})
export class ScheduleSlotDetailComponent {
  protected readonly id = input('');

  private readonly scheduling = inject(SchedulingService);
  private readonly destroyRef = inject(DestroyRef);

  protected readonly slot = signal<ScheduleSlotResponse | null>(null);
  protected readonly loading = signal(false);
  protected readonly notFound = signal(false);

  constructor() {
    effect(() => {
      const id = this.id();
      if (id && this.slot()?.id !== id) {
        this.load(id);
      }
    });
  }

  protected dayLabel(): string {
    const s = this.slot();
    return s ? dayOfWeekLabel(s.day_of_week) : '—';
  }

  protected startsAtLabel(): string {
    return timeLabel(this.slot()?.starts_at ?? null);
  }

  protected endsAtLabel(): string {
    return timeLabel(this.slot()?.ends_at ?? null);
  }

  protected termLabel(): string {
    const t = this.slot()?.term;
    if (!t) return 'Sin lapso específico';
    return t.name ? `Lapso ${t.term_number} · ${t.name}` : `Lapso ${t.term_number}`;
  }

  protected schoolYearLabel(): string {
    const sy = this.slot()?.school_year;
    return sy ? `${sy.code} · ${sy.name}` : '—';
  }

  protected sectionLabel(): string {
    return this.slot()?.course?.section ?? '—';
  }

  protected classroomLabel(): string {
    const c = this.slot()?.classroom;
    if (!c) return 'Sin aula';
    return c.name ? `${c.code} · ${c.name}` : c.code;
  }

  protected createdAtLabel(): string {
    const s = this.slot();
    return s ? formatDateTime(s.created_at) : '—';
  }

  protected updatedAtLabel(): string {
    const s = this.slot();
    return s ? formatDateTime(s.updated_at) : '—';
  }

  private load(id: string): void {
    this.loading.set(true);
    this.notFound.set(false);
    this.scheduling
      .getScheduleSlot(id)
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (s) => {
          this.slot.set(s);
          this.loading.set(false);
        },
        error: (err) => {
          if (err?.status === 404) {
            this.notFound.set(true);
          }
          this.loading.set(false);
        },
      });
  }
}