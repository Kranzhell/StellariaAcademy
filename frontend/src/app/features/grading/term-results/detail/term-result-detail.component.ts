import { Component, DestroyRef, computed, effect, inject, input, signal } from '@angular/core';
import { RouterLink } from '@angular/router';
import { takeUntilDestroyed } from '@angular/core/rxjs-interop';

import { SessionService } from '@core/session/session.service';
import { Permission } from '@core/auth/permissions';
import { personDisplayName } from '@core/utils/person-name';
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
import { IconComponent } from '@shared/icon/icon.component';

@Component({
  selector: 'stl-term-result-detail',
  imports: [RouterLink, IconComponent],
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
  protected readonly loadError = signal<string | null>(null);
  protected readonly notFound = signal(false);

  /** El supervisor con TermResultManage (Director/Coordinator) puede cerrar el
   *  lapso; la acción vive en el listado. Reservamos la señal para futuras
   *  acciones. */
  protected readonly canManage = computed(() =>
    this.session.hasPermission(Permission.TermResultManage),
  );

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
    this.loadError.set(null);
    this.notFound.set(false);
    this.grading
      .getTermResult(id)
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (result) => {
          this.result.set(result);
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
    const grade = formatGrade(r.quantitative_final, r.qualitative_ebra);
    return grade === '—' && r.descriptive_summary ? 'Descriptivo' : grade;
  }

  protected studentLabel(r: TermResultResponse): string {
    return personDisplayName(r.student?.first_names, r.student?.last_names);
  }

  protected subjectLabel(r: TermResultResponse): string {
    return r.subject_name ?? '—';
  }

  protected courseLabel(r: TermResultResponse): string {
    const course = r.course;
    if (!course) return '—';
    const level = course.academic_level_name ?? 'Curso';
    return `${level} · Sección ${course.section}`;
  }

  protected gradeTone(r: TermResultResponse): string {
    if (r.quantitative_final) return quantitativeGradeTone(r.quantitative_final);
    if (r.qualitative_ebra) return qualitativeGradeTone(r.qualitative_ebra);
    if (r.descriptive_summary) return 'bg-(--stl-info-bg) text-(--stl-info)';
    return 'bg-(--stl-sunken) text-(--stl-ink-muted)';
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
