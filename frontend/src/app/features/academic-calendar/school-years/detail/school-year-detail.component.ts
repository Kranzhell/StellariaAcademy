import { Component, DestroyRef, Input, computed, inject, signal } from '@angular/core';
import { RouterLink } from '@angular/router';
import { takeUntilDestroyed } from '@angular/core/rxjs-interop';

import { AcademicCalendarService } from '@features/academic-calendar/academic-calendar.service';
import {
  AcademicTermResponse,
  CreateAcademicTermRequest,
  SchoolYearResponse,
} from '@features/academic-calendar/academic-calendar.types';

// =============================================================================
// SchoolYearDetailComponent
// =============================================================================
// Vista de lectura de un año escolar con sub-card de lapsos vinculados.
// Soporta la creacion de nuevos lapsos via inline expansion row.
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
  protected readonly submitting = signal(false);
  protected readonly showCreateForm = signal(false);
  protected readonly errorMessage = signal<string | null>(null);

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

  protected readonly nextTermNumber = computed(() => {
    const max = this.terms().reduce((max, t) => Math.max(max, t.term_number), 0);
    return max + 1;
  });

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

  protected toggleCreateForm(): void {
    this.showCreateForm.update((v) => !v);
    this.errorMessage.set(null);
  }

  protected onFormSubmit(event: Event): void {
    const form = event.target as HTMLFormElement;
    const fd = new FormData(form);
    const startDate = fd.get('start_date') as string;
    const endDate = fd.get('end_date') as string;
    if (startDate && endDate && startDate >= endDate) {
      this.errorMessage.set('La fecha de inicio debe ser anterior a la fecha de fin.');
      return;
    }
    const termNumber = Number(fd.get('term_number'));
    if (isNaN(termNumber) || termNumber < 1) {
      this.errorMessage.set('El número de lapse debe ser un entero positivo.');
      return;
    }
    const req: CreateAcademicTermRequest = {
      term_number: termNumber,
      name: (fd.get('name') as string) || undefined,
      start_date: startDate,
      end_date: endDate,
      is_open: fd.has('is_open'),
      force_open: fd.has('force_open'),
    };
    this.submitting.set(true);
    this.errorMessage.set(null);
    this.academicCalendar
      .createTerm(this.id, req)
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (created) => {
          this.terms.update((current) => [...current, created]);
          this.submitting.set(false);
          this.showCreateForm.set(false);
          form.reset();
        },
        error: (err) => {
          this.submitting.set(false);
          this.errorMessage.set(err?.error?.message ?? 'No se pudo crear el lapse.');
        },
      });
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
