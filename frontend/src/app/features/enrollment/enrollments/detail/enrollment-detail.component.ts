import { Component, DestroyRef, effect, inject, input, signal } from '@angular/core';
import { RouterLink } from '@angular/router';
import { takeUntilDestroyed } from '@angular/core/rxjs-interop';

import { EnrollmentService } from '@features/enrollment/enrollment.service';
import { EnrollmentResponse } from '@features/enrollment/enrollment.types';
import {
  enrollmentStatusLabel,
  enrollmentStatusTone,
  formatDate,
  formatDateTime,
} from '@features/enrollment/utils/enrollment-presentation';

@Component({
  selector: 'stl-enrollment-detail',
  imports: [RouterLink],
  templateUrl: './enrollment-detail.component.html',
  styleUrl: './enrollment-detail.component.scss',
})
export class EnrollmentDetailComponent {
  protected readonly id = input('');

  private readonly enrollment = inject(EnrollmentService);
  private readonly destroyRef = inject(DestroyRef);

  protected readonly enrollmentData = signal<EnrollmentResponse | null>(null);
  protected readonly loading = signal(false);
  protected readonly notFound = signal(false);

  constructor() {
    effect(() => {
      const id = this.id();
      if (id && this.enrollmentData()?.id !== id) {
        this.load(id);
      }
    });
  }

  protected statusLabel(): string {
    const e = this.enrollmentData();
    return e ? enrollmentStatusLabel(e.status) : '';
  }

  protected statusTone(): string {
    const e = this.enrollmentData();
    return e ? enrollmentStatusTone(e.status) : '';
  }

  protected enrollmentDateLabel(): string {
    const e = this.enrollmentData();
    return e ? formatDate(e.enrollment_date) : '—';
  }

  protected withdrawalDateLabel(): string {
    return formatDate(this.enrollmentData()?.withdrawal_date ?? null);
  }

  protected createdAtLabel(): string {
    const e = this.enrollmentData();
    return e ? formatDateTime(e.created_at) : '—';
  }

  protected updatedAtLabel(): string {
    const e = this.enrollmentData();
    return e ? formatDateTime(e.updated_at) : '—';
  }

  protected studentCode(): string {
    return this.enrollmentData()?.student?.student_code ?? '—';
  }

  protected sectionLabel(): string {
    return this.enrollmentData()?.course?.section ?? '—';
  }

  private load(id: string): void {
    this.loading.set(true);
    this.notFound.set(false);
    this.enrollment
      .getEnrollment(id)
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (e) => {
          this.enrollmentData.set(e);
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