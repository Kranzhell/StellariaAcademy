import { Component, computed, DestroyRef, Input, inject, signal } from '@angular/core';
import { RouterLink } from '@angular/router';
import { takeUntilDestroyed } from '@angular/core/rxjs-interop';

import { getApiErrorStatus, getApiErrorMessage } from '@core/errors/api-error';
import { Permission } from '@core/auth/permissions';
import { SessionService } from '@core/session/session.service';
import { AcademicCalendarService } from '@features/academic-calendar/academic-calendar.service';
import {
  AcademicLevelResponse,
  GRADING_REGIME_LABEL,
  STAGE_LABEL,
} from '@features/academic-calendar/academic-calendar.types';
import { IconComponent } from '@shared/icon/icon.component';

// =============================================================================
// AcademicLevelDetailComponent
// =============================================================================
// Detalle de un nivel académico. Solo permite habilitar/deshabilitar el nivel;
// la estructura pedagógica se siembra con la migración.
// =============================================================================

@Component({
  selector: 'stl-academic-level-detail',
  imports: [RouterLink, IconComponent],
  templateUrl: './academic-level-detail.component.html',
  styleUrl: './academic-level-detail.component.scss',
})
export class AcademicLevelDetailComponent {
  @Input() id = '';

  private readonly academicCalendar = inject(AcademicCalendarService);
  private readonly destroyRef = inject(DestroyRef);
  private readonly session = inject(SessionService);

  protected readonly canManage = computed(() => this.session.can(Permission.AcademicCalendarManage));

  protected readonly level = signal<AcademicLevelResponse | null>(null);
  protected readonly loading = signal(false);
  protected readonly notFound = signal(false);
  protected readonly loadError = signal<string | null>(null);
  protected readonly saving = signal(false);
  protected readonly errorMessage = signal<string | null>(null);

  protected readonly stageLabel = STAGE_LABEL;
  protected readonly gradingRegimeLabel = GRADING_REGIME_LABEL;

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

  protected toggleActive(): void {
    const current = this.level();
    if (!current) return;
    this.saving.set(true);
    this.errorMessage.set(null);
    this.academicCalendar
      .updateAcademicLevel(current.id, { is_active: !current.is_active })
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (updated) => {
          this.level.set(updated);
          this.saving.set(false);
        },
        error: (err) => {
          this.saving.set(false);
          this.errorMessage.set(getApiErrorMessage(err, 'No se pudo cambiar la disponibilidad del nivel.'));
        },
      });
  }

  private load(id: string): void {
    this.loading.set(true);
    this.loadError.set(null);
    this.academicCalendar
      .getAcademicLevel(id)
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (l) => {
          this.level.set(l);
          this.loading.set(false);
        },
        error: (err) => {
          if (getApiErrorStatus(err) === 404) {
            this.notFound.set(true);
          } else {
            this.loadError.set(getApiErrorMessage(err, 'No se pudo cargar el nivel académico.'));
          }
          this.loading.set(false);
        },
      });
  }
  protected retryLoad(): void {
    this.loadError.set(null);
    this.notFound.set(false);
    this.load(this.id);
  }

}
