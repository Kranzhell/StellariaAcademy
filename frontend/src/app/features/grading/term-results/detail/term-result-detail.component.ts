import { Component, DestroyRef, computed, effect, inject, input, signal } from '@angular/core';
import { RouterLink } from '@angular/router';
import { takeUntilDestroyed } from '@angular/core/rxjs-interop';

import { SessionService } from '@core/session/session.service';
import { Permission } from '@core/auth/permissions';
import { GradingService } from '@features/grading/grading.service';
import { TermResultResponse } from '@features/grading/grading.types';
import {
  formatDateTime,
  formatGrade,
  qualitativeGradeLabel,
  qualitativeGradeTone,
  quantitativeGradeTone,
} from '@features/grading/utils/grading-presentation';

@Component({
  selector: 'stl-term-result-detail',
  imports: [RouterLink],
  templateUrl: './term-result-detail.component.html',
  styleUrl: './term-result-detail.component.scss',
})
export class TermResultDetailComponent {
  protected readonly id = input('');

  private readonly grading = inject(GradingService);
  private readonly session = inject(SessionService);
  private readonly destroyRef = inject(DestroyRef);

  protected readonly result = signal<TermResultResponse | null>(null);
  protected readonly loading = signal(false);
  protected readonly notFound = signal(false);

  /** El supervisor con GradeManage (Director/Coordinator/Administrative) puede
   *  crear resultados por lapso; sin embargo, la creación vive en otra
   *  pantalla. Reservamos la señal para futuras acciones. */
  protected readonly canManage = computed(() => this.session.hasPermission(Permission.GradeManage));

  constructor() {
    effect(() => {
      const id = this.id();
      if (id && this.result()?.id !== id) {
        this.load(id);
      }
    });
  }

  protected load(id: string): void {
    this.loading.set(true);
    this.notFound.set(false);
    this.grading
      .getTermResult(id)
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (r) => {
          this.result.set(r);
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

  protected gradeText(r: TermResultResponse): string {
    return formatGrade(r.quantitative_final, r.qualitative_final);
  }

  protected gradeTone(r: TermResultResponse): string {
    if (r.quantitative_final) return quantitativeGradeTone(r.quantitative_final);
    if (r.qualitative_final) return qualitativeGradeTone(r.qualitative_final);
    return 'bg-(--color-surface-sunken) text-(--color-text-muted)';
  }

  protected qualitativeLabel(letter: NonNullable<TermResultResponse['qualitative_final']>): string {
    return qualitativeGradeLabel(letter);
  }

  protected calculatedLabel(r: TermResultResponse): string {
    return formatDateTime(r.calculated_at);
  }

  protected closedAtLabel(r: TermResultResponse): string {
    return formatDateTime(r.closed_at);
  }

  protected termLabel(r: TermResultResponse): string {
    if (!r.term) return '—';
    const name = r.term.name ?? '';
    return name ? `Lapso ${r.term.term_number} · ${name}` : `Lapso ${r.term.term_number}`;
  }
}
