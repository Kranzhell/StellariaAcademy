import { Component, DestroyRef, computed, inject, signal } from '@angular/core';
import { RouterLink } from '@angular/router';
import { takeUntilDestroyed } from '@angular/core/rxjs-interop';

import { AcademicCalendarService } from '@features/academic-calendar/academic-calendar.service';
import {
  AcademicLevelResponse,
  CreateAcademicLevelRequest,
  Page,
} from '@features/academic-calendar/academic-calendar.types';

// =============================================================================
// AcademicLevelsListComponent
// =============================================================================
// Listado paginado de niveles académicos. Soporta carga incremental via cursor
// y la creacion de nuevos niveles via <details>/<summary> expandible.
// =============================================================================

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
  protected readonly submitting = signal(false);
  protected readonly errorMessage = signal<string | null>(null);

  protected readonly hasMore = computed(() => this.nextCursor() !== null);
  protected readonly isEmpty = computed(() => this.items().length === 0 && !this.loading());
  protected readonly sorted = computed(() =>
    [...this.items()].sort((a, b) => a.level_number - b.level_number),
  );

  constructor() {
    this.loadPage(null);
  }

  protected onFormSubmit(event: Event): void {
    const form = event.target as HTMLFormElement;
    const fd = new FormData(form);
    const levelNumber = Number(fd.get('level_number'));
    if (isNaN(levelNumber) || levelNumber < 1) {
      this.errorMessage.set('El nivel debe ser un número positivo.');
      return;
    }
    const req: CreateAcademicLevelRequest = {
      level_number: levelNumber,
      name: fd.get('name') as string,
      stage: fd.get('stage') as string,
      default_grading_scale: fd.get('default_grading_scale') as string,
    };
    this.submitting.set(true);
    this.errorMessage.set(null);
    this.academicCalendar
      .createAcademicLevel(req)
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (created) => {
          this.items.update((current) => [...current, created]);
          this.submitting.set(false);
          form.reset();
          (form.querySelector('[name="level_number"]') as HTMLInputElement)?.focus();
        },
        error: (err) => {
          this.submitting.set(false);
          this.errorMessage.set(err?.error?.message ?? 'No se pudo crear el nivel.');
        },
      });
  }

  protected loadPage(cursor: string | null): void {
    this.loading.set(true);
    this.academicCalendar
      .listAcademicLevels(cursor === null ? undefined : { cursor })
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (page: Page<AcademicLevelResponse>) => {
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
}
