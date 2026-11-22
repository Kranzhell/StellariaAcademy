import { Component, DestroyRef, computed, inject, signal } from '@angular/core';
import { RouterLink } from '@angular/router';
import { takeUntilDestroyed } from '@angular/core/rxjs-interop';

import { getApiErrorMessage } from '@core/errors/api-error';
import { AcademicCalendarService } from '@features/academic-calendar/academic-calendar.service';
import {
  AcademicLevelResponse,
  AcademicStage,
  GRADING_REGIME_LABEL,
  STAGE_LABEL,
} from '@features/academic-calendar/academic-calendar.types';
import { IconComponent } from '@shared/icon/icon.component';
import { SectionTabItem, SectionTabsComponent } from '@shared/section-tabs/section-tabs.component';

// =============================================================================
// AcademicLevelsListComponent
// =============================================================================
// Listado de los 15 niveles sembrados por la migración. No se crean ni se
// borran: solo se habilita/deshabilita `is_active` (PATCH). La lista se agrupa
// por etapa en orden pedagógico.
// =============================================================================

interface StageGroup {
  stage: AcademicStage;
  label: string;
  items: AcademicLevelResponse[];
}

@Component({
  selector: 'stl-academic-levels-list',
  imports: [RouterLink, IconComponent, SectionTabsComponent],
  templateUrl: './academic-levels-list.component.html',
  styleUrl: './academic-levels-list.component.scss',
})
export class AcademicLevelsListComponent {
  protected readonly sectionTabs: readonly SectionTabItem[] = [
    { label: 'Años', route: '/academic-calendar/school-years' },
    { label: 'Niveles', route: '/academic-calendar/academic-levels' },
  ];

  private readonly academicCalendar = inject(AcademicCalendarService);
  private readonly destroyRef = inject(DestroyRef);

  protected readonly items = signal<AcademicLevelResponse[]>([]);
  protected readonly loading = signal(false);
  protected readonly loadError = signal<string | null>(null);
  protected readonly saving = signal(false);
  protected readonly errorMessage = signal<string | null>(null);

  protected readonly isEmpty = computed(
    () => this.items().length === 0 && !this.loading() && !this.loadError(),
  );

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
  protected readonly gradingRegimeLabel = GRADING_REGIME_LABEL;

  constructor() {
    this.load();
  }

  protected load(): void {
    this.loading.set(true);
    this.loadError.set(null);
    this.academicCalendar
      .listAcademicLevels()
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (levels) => {
          this.items.set(levels);
          this.loading.set(false);
        },
        error: (err) => {
          this.loadError.set(getApiErrorMessage(err, 'No se pudieron cargar los niveles académicos.'));
          this.loading.set(false);
        },
      });
  }
  protected retryLoad(): void {
    this.loadError.set(null);
    this.load();
  }


  protected toggleActive(level: AcademicLevelResponse): void {
    this.saving.set(true);
    this.errorMessage.set(null);
    this.academicCalendar
      .updateAcademicLevel(level.id, { is_active: !level.is_active })
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (updated) => {
          this.items.update((current) =>
            current.map((l) => (l.id === updated.id ? updated : l)),
          );
          this.saving.set(false);
        },
        error: (err) => {
          this.saving.set(false);
          this.errorMessage.set(getApiErrorMessage(err, 'No se pudo cambiar la disponibilidad del nivel.'));
        },
      });
  }
}
