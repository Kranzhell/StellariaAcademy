import { Component, DestroyRef, computed, inject, signal } from '@angular/core';
import { RouterLink } from '@angular/router';
import { takeUntilDestroyed } from '@angular/core/rxjs-interop';

import { getApiErrorMessage } from '@core/errors/api-error';
import {
  blobErrorDescription,
  downloadBlob,
  filenameFromDisposition,
} from '@core/utils/download-file.util';
import { SessionService } from '@core/session/session.service';
import { EnrollmentService } from '@features/enrollment/enrollment.service';
import { CourseResponse } from '@features/enrollment/enrollment.types';
import { courseSectionBadge } from '@features/enrollment/utils/enrollment-presentation';
import { GradingService } from '@features/grading/grading.service';
import { MyScopeResponse } from '@features/grading/grading.types';
import { IconComponent } from '@shared/icon/icon.component';

interface SubjectCard {
  readonly id: string;
  readonly title: string;
  readonly courseLabel: string;
  readonly termId: string | null;
}

@Component({
  selector: 'stl-teacher-panel',
  imports: [RouterLink, IconComponent],
  templateUrl: './teacher-panel.component.html',
  styleUrl: './teacher-panel.component.scss',
})
export class TeacherPanelComponent {
  private readonly grading = inject(GradingService);
  private readonly enrollment = inject(EnrollmentService);
  private readonly session = inject(SessionService);
  private readonly destroyRef = inject(DestroyRef);

  private readonly scope = signal<MyScopeResponse | null>(null);
  private readonly courses = signal<CourseResponse[]>([]);
  private readonly studentCounts = signal<Map<string, number>>(new Map());
  private readonly scopeLoaded = signal(false);
  private readonly coursesLoaded = signal(false);

  readonly loading = computed(() => !this.scopeLoaded() || !this.coursesLoaded());
  readonly error = signal<string | null>(null);
  readonly downloading = signal(false);
  readonly downloadError = signal<string | null>(null);

  private readonly employeeId = this.session.user()?.employee_id ?? null;

  readonly greeting = computed(() => {
    const email = this.session.user()?.email ?? '';
    const first = (email.split('@')[0] ?? '').split(/[._-]/)[0] ?? '';
    return first ? `Hola, ${first.charAt(0).toUpperCase()}${first.slice(1)}` : 'Hola';
  });

  readonly writable = computed(
    () => this.scope()?.course_subjects.filter((subject) => subject.can_write) ?? [],
  );
  readonly homeroomCourses = computed(() =>
    this.courses().filter((course) => course.homeroom_teacher_id === this.employeeId),
  );
  readonly supportCourses = computed(() =>
    this.courses().filter(
      (course) =>
        course.homeroom_teacher_id !== this.employeeId &&
        (course.assistant_teacher_id === this.employeeId ||
          course.substitute_teacher_id === this.employeeId),
    ),
  );

  readonly profile = computed<'homeroom' | 'support' | 'specialist' | 'empty'>(() => {
    if (this.homeroomCourses().length > 0) return 'homeroom';
    if (this.supportCourses().length > 0) return 'support';
    if (this.writable().length > 0) return 'specialist';
    return 'empty';
  });

  readonly mainCourse = computed(
    () => this.homeroomCourses()[0] ?? this.supportCourses()[0] ?? null,
  );
  readonly courseLabel = computed(() => {
    const course = this.mainCourse();
    return course
      ? courseSectionBadge(course.academic_level?.name, course.section)
      : '';
  });
  readonly students = computed(() => {
    const course = this.mainCourse();
    return course ? (this.studentCounts().get(course.id) ?? 0) : 0;
  });
  readonly activeTerm = computed(() => {
    const course = this.mainCourse();
    const subject =
      this.writable().find((item) => item.course_id === course?.id) ?? this.writable()[0];
    const term = subject?.available_terms[0];
    return term?.name ?? (term ? `Lapso ${term.term_number}` : '—');
  });

  readonly activeTermId = computed(
    () =>
      this.writable().find((item) => item.course_id === this.mainCourse()?.id)?.available_terms[0]
        ?.id ??
      this.subjectCards()[0]?.termId ??
      null,
  );

  readonly subjectCards = computed<SubjectCard[]>(() =>
    this.writable().map((subject) => {
      const course = this.courses().find((item) => item.id === subject.course_id);
      return {
        id: subject.id,
        title: subject.subject_name,
        courseLabel: course
          ? courseSectionBadge(course.academic_level?.name, course.section)
          : courseSectionBadge(null, subject.course_section),
        termId: subject.available_terms[0]?.id ?? null,
      };
    }),
  );

  readonly specialtyName = computed(() => this.subjectCards()[0]?.title ?? '—');

  constructor() {
    this.grading
      .getMyScope()
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (scope) => {
          this.scope.set(scope);
          this.scopeLoaded.set(true);
        },
        error: (err) => {
          this.error.set(getApiErrorMessage(err, 'No se pudo cargar tu alcance docente.'));
          this.scopeLoaded.set(true);
        },
      });

    this.enrollment
      .listCourses({ page: 1, page_size: 100 })
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (page) => {
          this.courses.set(page.items);
          this.coursesLoaded.set(true);
          for (const course of page.items) {
            this.enrollment
              .listEnrollments({ course_id: course.id, page: 1, page_size: 1 })
              .pipe(takeUntilDestroyed(this.destroyRef))
              .subscribe({
                next: (enrollments) =>
                  this.studentCounts.update((current) =>
                    new Map(current).set(course.id, enrollments.total_items),
                  ),
              });
          }
        },
        error: (err) => {
          this.error.set(getApiErrorMessage(err, 'No se pudieron cargar tus cursos.'));
          this.coursesLoaded.set(true);
        },
      });
  }

  protected downloadSectionPdf(): void {
    const course = this.mainCourse();
    const termId = this.activeTermId();
    if (!course || !termId || this.downloading()) {
      return;
    }
    this.downloading.set(true);
    this.downloadError.set(null);
    this.grading
      .downloadCourseReportCardsPdf(course.id, termId)
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (response) => {
          this.downloading.set(false);
          downloadBlob(
            response.body ?? new Blob(),
            filenameFromDisposition(response.headers.get('Content-Disposition')) ??
              `boletines-seccion-${course.section}-lapso.pdf`,
          );
        },
        error: async (err: unknown) => {
          this.downloading.set(false);
          this.downloadError.set(
            await blobErrorDescription(err, 'No se pudieron generar los boletines en PDF.'),
          );
        },
      });
  }
}
