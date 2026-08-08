import { Component, DestroyRef, Input, computed, inject, signal } from '@angular/core';
import { RouterLink } from '@angular/router';
import { takeUntilDestroyed } from '@angular/core/rxjs-interop';

import { AcademicCalendarService } from '@features/academic-calendar/academic-calendar.service';
import { AcademicTermResponse, SchoolYearResponse } from '@features/academic-calendar/academic-calendar.types';

// =============================================================================
// SchoolYearDetailComponent
// =============================================================================
// Vista de lectura de un año escolar con sub-card de lapsos vinculados.
// Resuelve la `id` via `withComponentInputBinding`.
// =============================================================================

@Component({
  selector: 'stl-school-year-detail',
  imports: [RouterLink],
  templateUrl: './school-year-detail.component.html',
  styleUrl: './school-year-detail.component.scss',
})
export class SchoolYearDetailComponent {
  @Input() id = '';

  private readonly academicCalendar = inject(AcademicCalendarService);
  private readonly destroyRef = inject(DestroyRef);

  protected readonly schoolYear = signal<SchoolYearResponse | null>(null);
  protected readonly terms = signal<AcademicTermResponse[]>([]);
  protected readonly loading = signal(false);

  protected readonly dateRange = computed(() => {
    const y = this.schoolYear();
    if (!y) return null;
    const opts: Intl.DateTimeFormatOptions = { day: '2-digit', month: 'long', year: 'numeric' };
    const s = new Intl.DateTimeFormat('es-VE', opts).format(new Date(y.start_date));
    const e = new Intl.DateTimeFormat('es-VE', opts).format(new Date(y.end_date));
    return `${s} – ${e}`;
  });

  protected readonly termsSorted = computed(() =>
    [...this.terms()].sort((a, b) => a.term_number - b.term_number),
  );

  constructor() {
    if (this.id) {
      this.load(this.id);
    }
  }

  ngOnChanges(): void {
    if (this.id && this.schoolYear()?.id !== this.id) {
      this.load(this.id);
    }
  }

  private load(id: string): void {
    this.loading.set(true);
    this.schoolYear.set(null);
    this.terms.set([]);

    this.academicCalendar
      .getSchoolYear(id)
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (y) => {
          this.schoolYear.set(y);
          this.loading.set(false);
          this.loadTerms(id);
        },
        error: () => {
          this.loading.set(false);
        },
      });
  }

  private loadTerms(schoolYearId: string): void {
    this.academicCalendar
      .listTerms(schoolYearId)
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (page) => this.terms.set(page.items),
      });
  }

  protected formatTermRange(start: string, end: string): string {
    const opts: Intl.DateTimeFormatOptions = { day: '2-digit', month: 'short', year: 'numeric' };
    return `${new Intl.DateTimeFormat('es-VE', opts).format(new Date(start))} – ${new Intl.DateTimeFormat('es-VE', opts).format(new Date(end))}`;
  }
}
