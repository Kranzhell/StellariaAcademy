import { Component, DestroyRef, effect, inject, input, signal } from '@angular/core';
import { RouterLink } from '@angular/router';
import { takeUntilDestroyed } from '@angular/core/rxjs-interop';

import { EnrollmentService } from '@features/enrollment/enrollment.service';
import { SubjectResponse } from '@features/enrollment/enrollment.types';
import {
  formatDateTime,
  gradingScaleLabel,
  isQuantitativeScale,
} from '@features/enrollment/utils/enrollment-presentation';

@Component({
  selector: 'stl-subject-detail',
  imports: [RouterLink],
  templateUrl: './subject-detail.component.html',
  styleUrl: './subject-detail.component.scss',
})
export class SubjectDetailComponent {
  protected readonly id = input('');

  private readonly enrollment = inject(EnrollmentService);
  private readonly destroyRef = inject(DestroyRef);

  protected readonly subject = signal<SubjectResponse | null>(null);
  protected readonly loading = signal(false);
  protected readonly notFound = signal(false);

  constructor() {
    effect(() => {
      const id = this.id();
      if (id && this.subject()?.id !== id) {
        this.load(id);
      }
    });
  }

  protected scaleLabel(s: SubjectResponse): string {
    return gradingScaleLabel(s.default_grading_scale);
  }

  protected scaleKind(s: SubjectResponse): string {
    return isQuantitativeScale(s.default_grading_scale)
      ? 'Cuantitativa'
      : 'Cualitativa';
  }

  protected createdAtLabel(s: SubjectResponse): string {
    return formatDateTime(s.created_at);
  }

  protected updatedAtLabel(s: SubjectResponse): string {
    return formatDateTime(s.updated_at);
  }

  private load(id: string): void {
    this.loading.set(true);
    this.notFound.set(false);
    this.enrollment
      .getSubject(id)
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (s) => {
          this.subject.set(s);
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
}