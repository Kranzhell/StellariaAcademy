import { Component, DestroyRef, effect, inject, input, signal } from '@angular/core';
import { RouterLink } from '@angular/router';
import { takeUntilDestroyed } from '@angular/core/rxjs-interop';

import { EnrollmentService } from '@features/enrollment/enrollment.service';
import { CourseResponse, Page } from '@features/enrollment/enrollment.types';
import { formatDateTime } from '@features/enrollment/utils/enrollment-presentation';

@Component({
  selector: 'stl-course-detail',
  imports: [RouterLink],
  templateUrl: './course-detail.component.html',
  styleUrl: './course-detail.component.scss',
})
export class CourseDetailComponent {
  protected readonly id = input('');

  private readonly enrollment = inject(EnrollmentService);
  private readonly destroyRef = inject(DestroyRef);

  protected readonly course = signal<CourseResponse | null>(null);
  protected readonly loading = signal(false);
  protected readonly notFound = signal(false);

  /// Materias del curso (course_subjects). Se cargan al renderizar el detail.
  protected readonly courseSubjects = signal<Array<{
    id: string;
    name: string | null;
    code: string | null;
    weekly_hours: number;
  }>>([]);
  protected readonly csLoading = signal(false);

  constructor() {
    effect(() => {
      const id = this.id();
      if (id && this.course()?.id !== id) {
        this.load(id);
      }
    });
  }

  protected schoolYearLabel(): string {
    return this.course()?.school_year?.name ?? '—';
  }

  protected levelLabel(): string {
    return this.course()?.academic_level?.name ?? '—';
  }

  protected updatedAtLabel(): string {
    const c = this.course();
    return c ? formatDateTime(c.updated_at) : '—';
  }

  private load(id: string): void {
    this.loading.set(true);
    this.notFound.set(false);
    this.enrollment
      .getCourse(id)
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (c) => {
          this.course.set(c);
          this.loading.set(false);
          this.loadCourseSubjects(c.id);
        },
        error: (err) => {
          if (err?.status === 404) {
            this.notFound.set(true);
          }
          this.loading.set(false);
        },
      });
  }

  private loadCourseSubjects(courseId: string): void {
    this.csLoading.set(true);
    this.enrollment
      .listCourseSubjects(courseId)
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (page: Page<{
          id: string;
          weekly_hours: number;
          subject: { id: string; code: string | null; name: string } | null;
        }>) => {
          this.courseSubjects.set(
            page.items.map((cs) => ({
              id: cs.id,
              name: cs.subject?.name ?? null,
              code: cs.subject?.code ?? null,
              weekly_hours: cs.weekly_hours,
            })),
          );
          this.csLoading.set(false);
        },
        error: () => {
          this.csLoading.set(false);
        },
      });
  }
}