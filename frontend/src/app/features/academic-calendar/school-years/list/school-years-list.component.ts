import { Component, DestroyRef, ElementRef, ViewChild, computed, inject, signal } from '@angular/core';
import { RouterLink } from '@angular/router';
import { takeUntilDestroyed } from '@angular/core/rxjs-interop';

import { AcademicCalendarService } from '@features/academic-calendar/academic-calendar.service';
import {
  CreateSchoolYearRequest,
  Page,
  SchoolYearResponse,
} from '@features/academic-calendar/academic-calendar.types';

// =============================================================================
// SchoolYearsListComponent
// =============================================================================
// Listado paginado de años escolares. Soporta carga incremental via cursor
// y la creacion de nuevos años via <dialog>.
// =============================================================================

@Component({
  selector: 'stl-school-years-list',
  imports: [RouterLink],
  templateUrl: './school-years-list.component.html',
  styleUrl: './school-years-list.component.scss',
})
export class SchoolYearsListComponent {
  @ViewChild('createDialog') private createDialogRef!: ElementRef<HTMLDialogElement>;

  private readonly academicCalendar = inject(AcademicCalendarService);
  private readonly destroyRef = inject(DestroyRef);

  protected readonly items = signal<SchoolYearResponse[]>([]);
  protected readonly nextCursor = signal<string | null>(null);
  protected readonly loading = signal(false);
  protected readonly submitting = signal(false);
  protected readonly errorMessage = signal<string | null>(null);

  protected readonly hasMore = computed(() => this.nextCursor() !== null);
  protected readonly isEmpty = computed(() => this.items().length === 0 && !this.loading());

  constructor() {
    this.loadPage(null);
  }

  protected openCreateDialog(): void {
    this.errorMessage.set(null);
    const dialog = this.createDialogRef.nativeElement;
    dialog.showModal();
  }

  protected closeCreateDialog(): void {
    const dialog = this.createDialogRef.nativeElement;
    dialog.close();
  }

  protected onDialogBackdropClick(event: MouseEvent): void {
    const dialog = this.createDialogRef.nativeElement;
    if (event.target === dialog) {
      dialog.close();
    }
  }

  protected onFormSubmit(event: Event): void {
    event.preventDefault();
    const form = event.target as HTMLFormElement;
    const fd = new FormData(form);
    const startDate = fd.get('start_date') as string;
    const endDate = fd.get('end_date') as string;
    if (startDate && endDate && startDate >= endDate) {
      this.errorMessage.set('La fecha de inicio debe ser anterior a la fecha de fin.');
      return;
    }
    const req: CreateSchoolYearRequest = {
      code: fd.get('code') as string,
      name: fd.get('name') as string,
      start_date: startDate,
      end_date: endDate,
      is_current: fd.has('is_current'),
    };
    this.onCreateSubmit(req);
  }

  protected onCreateSubmit(form: CreateSchoolYearRequest): void {
    this.submitting.set(true);
    this.errorMessage.set(null);
    this.academicCalendar
      .createSchoolYear(form)
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (created) => {
          this.items.update((current) => [created, ...current]);
          this.submitting.set(false);
          this.closeCreateDialog();
        },
        error: (err) => {
          this.submitting.set(false);
          this.errorMessage.set(err?.error?.message ?? 'No se pudo crear el año escolar.');
        },
      });
  }

  protected loadPage(cursor: string | null): void {
    this.loading.set(true);
    this.academicCalendar
      .listSchoolYears(cursor === null ? undefined : { cursor })
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (page: Page<SchoolYearResponse>) => {
          this.items.update((current) => cursor === null ? page.items : [...current, ...page.items]);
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

  protected formatDateRange(start: string, end: string): string {
    const opts: Intl.DateTimeFormatOptions = { day: '2-digit', month: 'short', year: 'numeric' };
    const s = new Intl.DateTimeFormat('es-VE', opts).format(new Date(start));
    const e = new Intl.DateTimeFormat('es-VE', opts).format(new Date(end));
    return `${s} – ${e}`;
  }
}
