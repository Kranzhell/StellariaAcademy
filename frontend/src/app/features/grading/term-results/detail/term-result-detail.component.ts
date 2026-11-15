import { Component, DestroyRef, computed, effect, inject, input, signal } from '@angular/core';
import { ActivatedRoute, RouterLink } from '@angular/router';
import { takeUntilDestroyed } from '@angular/core/rxjs-interop';

import { SessionService } from '@core/session/session.service';
import { Permission } from '@core/auth/permissions';
import { getApiErrorStatus, getApiErrorMessage } from '@core/errors/api-error';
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
  private readonly route = inject(ActivatedRoute);
  private readonly destroyRef = inject(DestroyRef);

  protected readonly result = signal<TermResultResponse | null>(null);
  protected readonly loading = signal(false);
  protected readonly loadError = signal<string | null>(null);
  protected readonly notFound = signal(false);

  /** El supervisor con GradeManage (Director/Coordinator) puede cerrar el
   *  lapso; la acción vive en el listado. Reservamos la señal para futuras
   *  acciones. */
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
    const params = this.route.snapshot.queryParamMap;
    const courseSubjectId = params.get('course_subject_id');
    const termId = params.get('term_id');
    if (!courseSubjectId || !termId) {
      this.notFound.set(true);
      return;
    }
    this.loading.set(true);
    this.loadError.set(null);
    this.notFound.set(false);
    this.grading
      .listTermResults(courseSubjectId, { term_id: termId, page: 1, page_size: 50 })
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (response) => {
          const found = response.items.find((result) => result.id === id) ?? null;
          if (found) {
            found.via_homeroom_view = response.via_homeroom_view;
          }
          this.result.set(found);
          this.notFound.set(found === null);
          this.loading.set(false);
        },
        error: (err) => {
          if (getApiErrorStatus(err) === 404) {
            this.notFound.set(true);
          } else {
            this.loadError.set(getApiErrorMessage(err, 'No se pudo cargar el resultado del lapso.'));
          }
          this.loading.set(false);
        },
      });
  }
  protected retryLoad(): void {
    this.loadError.set(null);
    this.notFound.set(false);
    this.load(this.id());
  }


  protected gradeText(r: TermResultResponse): string {
    return formatGrade(r.quantitative_final, r.qualitative_ebra);
  }

  protected gradeTone(r: TermResultResponse): string {
    if (r.quantitative_final) return quantitativeGradeTone(r.quantitative_final);
    if (r.qualitative_ebra) return qualitativeGradeTone(r.qualitative_ebra);
    return 'bg-(--color-surface-sunken) text-(--color-text-muted)';
  }

  protected qualitativeLabel(letter: NonNullable<TermResultResponse['qualitative_ebra']>): string {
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
