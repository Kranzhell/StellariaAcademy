import { Component, DestroyRef, Input, computed, inject, signal } from '@angular/core';
import { RouterLink } from '@angular/router';
import { takeUntilDestroyed } from '@angular/core/rxjs-interop';

import { AcademicCalendarService } from '@features/academic-calendar/academic-calendar.service';
import {
  AcademicTermResponse,
  SchoolYearResponse,
  UpdateAcademicTermRequest,
  UpdateSchoolYearRequest,
} from '@features/academic-calendar/academic-calendar.types';

// =============================================================================
// SchoolYearDetailComponent
// =============================================================================
// Vista de lectura de un año escolar con edición inline de fechas y flag de
// vigente. Los 3 lapsos vienen auto-creados al crear el año; el detalle solo
// permite ajustar fechas por lapso.
// =============================================================================

interface LapsoDraft {
  start_date: string;
  end_date: string;
  dirty: boolean;
}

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
  protected readonly saving = signal(false);
  protected readonly errorMessage = signal<string | null>(null);
  protected readonly successMessage = signal<string | null>(null);

  // ── Borradores de edición inline ─────────────────────────────────────────

  protected readonly schoolYearDraft = signal<{
    start_date: string;
    end_date: string;
    dirty: boolean;
  } | null>(null);

  protected readonly termDrafts = signal<Map<string, LapsoDraft>>(new Map());

  protected readonly dateRange = computed(() => {
    const y = this.schoolYear();
    if (!y) return null;
    const opts: Intl.DateTimeFormatOptions = {
      day: '2-digit',
      month: 'long',
      year: 'numeric',
    };
    const s = new Intl.DateTimeFormat('es-VE', opts).format(new Date(y.start_date));
    const e = new Intl.DateTimeFormat('es-VE', opts).format(new Date(y.end_date));
    return `${s} – ${e}`;
  });

  protected readonly termsSorted = computed(() =>
    [...this.terms()].sort((a, b) => a.term_number - b.term_number),
  );

  protected readonly canSaveSchoolYear = computed(() => {
    const draft = this.schoolYearDraft();
    if (!draft || !draft.dirty) return false;
    return draft.start_date < draft.end_date;
  });

  protected readonly canSaveTerm = (termId: string) =>
    computed(() => {
      const draft = this.termDrafts().get(termId);
      if (!draft || !draft.dirty) return false;
      return draft.start_date < draft.end_date;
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

  // ── Edición del año escolar ──────────────────────────────────────────────

  protected initSchoolYearDraft(): void {
    const y = this.schoolYear();
    if (!y) return;
    this.schoolYearDraft.set({
      start_date: y.start_date,
      end_date: y.end_date,
      dirty: false,
    });
  }

  protected onSchoolYearStartChange(value: string): void {
    this.schoolYearDraft.update((d) =>
      d ? { ...d, start_date: value, dirty: true } : d,
    );
  }

  protected onSchoolYearEndChange(value: string): void {
    this.schoolYearDraft.update((d) =>
      d ? { ...d, end_date: value, dirty: true } : d,
    );
  }

  protected saveSchoolYear(): void {
    const draft = this.schoolYearDraft();
    const current = this.schoolYear();
    if (!draft || !current || !draft.dirty) return;
    if (draft.start_date >= draft.end_date) {
      this.errorMessage.set('La fecha de inicio debe ser anterior a la fecha de fin.');
      return;
    }
    this.saving.set(true);
    this.errorMessage.set(null);
    const body: UpdateSchoolYearRequest = {
      start_date: draft.start_date,
      end_date: draft.end_date,
    };
    this.academicCalendar
      .updateSchoolYear(current.id, body)
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (updated) => {
          this.schoolYear.set(updated);
          this.schoolYearDraft.set({
            start_date: updated.start_date,
            end_date: updated.end_date,
            dirty: false,
          });
          this.saving.set(false);
          this.successMessage.set('Fechas actualizadas.');
        },
        error: (err) => {
          this.saving.set(false);
          this.errorMessage.set(
            err?.error?.message ?? 'No se pudieron guardar los cambios.',
          );
        },
      });
  }

  protected toggleCurrent(): void {
    const current = this.schoolYear();
    if (!current) return;
    this.saving.set(true);
    const body: UpdateSchoolYearRequest = { is_current: !current.is_current };
    this.academicCalendar
      .updateSchoolYear(current.id, body)
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (updated) => {
          this.schoolYear.set(updated);
          this.saving.set(false);
          this.successMessage.set(
            updated.is_current
              ? 'Marcado como año vigente.'
              : 'Ya no es el año vigente.',
          );
        },
        error: (err) => {
          this.saving.set(false);
          this.errorMessage.set(
            err?.error?.message ?? 'No se pudo cambiar el estado.',
          );
        },
      });
  }

  // ── Edición de lapsos ────────────────────────────────────────────────────

  protected initTermDraft(term: AcademicTermResponse): void {
    this.termDrafts.update((m) => {
      if (m.has(term.id)) return m;
      const next = new Map(m);
      next.set(term.id, {
        start_date: term.start_date,
        end_date: term.end_date,
        dirty: false,
      });
      return next;
    });
  }

  protected onTermStartChange(termId: string, value: string): void {
    this.termDrafts.update((m) => {
      const draft = m.get(termId);
      if (!draft) return m;
      const next = new Map(m);
      next.set(termId, { ...draft, start_date: value, dirty: true });
      return next;
    });
  }

  protected onTermEndChange(termId: string, value: string): void {
    this.termDrafts.update((m) => {
      const draft = m.get(termId);
      if (!draft) return m;
      const next = new Map(m);
      next.set(termId, { ...draft, end_date: value, dirty: true });
      return next;
    });
  }

  protected saveTerm(term: AcademicTermResponse): void {
    const draft = this.termDrafts().get(term.id);
    if (!draft || !draft.dirty) return;
    if (draft.start_date >= draft.end_date) {
      this.errorMessage.set('La fecha de inicio debe ser anterior a la fecha de fin.');
      return;
    }
    this.saving.set(true);
    this.errorMessage.set(null);
    const body: UpdateAcademicTermRequest = {
      start_date: draft.start_date,
      end_date: draft.end_date,
    };
    this.academicCalendar
      .updateTerm(this.id, term.id, body)
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (updated) => {
          this.terms.update((current) =>
            current.map((t) => (t.id === updated.id ? updated : t)),
          );
          this.termDrafts.update((m) => {
            const next = new Map(m);
            next.set(updated.id, {
              start_date: updated.start_date,
              end_date: updated.end_date,
              dirty: false,
            });
            return next;
          });
          this.saving.set(false);
          this.successMessage.set(`${updated.name ?? 'Lapso'} actualizado.`);
        },
        error: (err) => {
          this.saving.set(false);
          this.errorMessage.set(
            err?.error?.message ?? 'No se pudieron guardar los cambios.',
          );
        },
      });
  }

  protected resetTermDraft(term: AcademicTermResponse): void {
    this.termDrafts.update((m) => {
      const next = new Map(m);
      next.set(term.id, {
        start_date: term.start_date,
        end_date: term.end_date,
        dirty: false,
      });
      return next;
    });
  }

  protected formatTermRange(start: string, end: string): string {
    const opts: Intl.DateTimeFormatOptions = {
      day: '2-digit',
      month: 'short',
      year: 'numeric',
    };
    return `${new Intl.DateTimeFormat('es-VE', opts).format(new Date(start))} – ${new Intl.DateTimeFormat('es-VE', opts).format(new Date(end))}`;
  }

  protected termName(term: AcademicTermResponse): string {
    if (term.name) return term.name;
    return `${term.term_number}° Lapso`;
  }

  // ── Carga ────────────────────────────────────────────────────────────────

  private load(id: string): void {
    this.loading.set(true);
    this.schoolYear.set(null);
    this.terms.set([]);
    this.termDrafts.set(new Map());

    this.academicCalendar
      .getSchoolYear(id)
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (y) => {
          this.schoolYear.set(y);
          this.schoolYearDraft.set({
            start_date: y.start_date,
            end_date: y.end_date,
            dirty: false,
          });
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
        next: (page) => {
          this.terms.set(page.items);
          for (const t of page.items) {
            this.initTermDraft(t);
          }
        },
      });
  }
}
