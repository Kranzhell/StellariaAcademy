import { Component, DestroyRef, OnInit, computed, inject, signal } from '@angular/core';
import { takeUntilDestroyed } from '@angular/core/rxjs-interop';
import { FormControl, ReactiveFormsModule } from '@angular/forms';
import { Router, RouterLink } from '@angular/router';
import { Subject, catchError, debounceTime, distinctUntilChanged, map, of, takeUntil } from 'rxjs';

import { getApiErrorMessage, getApiErrorStatus } from '@core/errors/api-error';
import { SessionService } from '@core/session/session.service';
import { fetchAllPages } from '@core/utils/fetch-all-pages.util';
import { personDisplayName } from '@core/utils/person-name';
import { AcademicCalendarService } from '@features/academic-calendar/academic-calendar.service';
import { SchoolYearResponse } from '@features/academic-calendar/academic-calendar.types';
import {
  CourseResponse,
  EnrollmentResponse,
} from '@features/enrollment/enrollment.types';
import { EnrollmentService } from '@features/enrollment/enrollment.service';
import {
  courseSectionBadge,
  enrollmentStatusLabel,
  enrollmentStatusTone,
  formatDate,
} from '@features/enrollment/utils/enrollment-presentation';
import { IconComponent } from '@shared/icon/icon.component';
import { SelectComponent, SelectOption } from '@shared/select/select.component';
import { TextInputComponent } from '@shared/text-input/text-input.component';

const LAN_ERROR =
  'No se pudo conectar con el servidor. Comprueba la conexión a la red y vuelve a intentarlo.';

/**
 * Vista del Docente Guía dentro de `/enrollment/enrollments`. No administra
 * matrículas: muestra los estudiantes de su(s) curso(s) guía del año activo,
 * con búsqueda en servidor y acceso a la ficha y al boletín.
 */
@Component({
  selector: 'stl-mi-curso',
  imports: [RouterLink, ReactiveFormsModule, TextInputComponent, SelectComponent, IconComponent],
  templateUrl: './mi-curso.component.html',
  styleUrl: './mi-curso.component.scss',
})
export class MiCursoComponent implements OnInit {
  private readonly enrollment = inject(EnrollmentService);
  private readonly academicCalendar = inject(AcademicCalendarService);
  private readonly session = inject(SessionService);
  private readonly router = inject(Router);
  private readonly destroyRef = inject(DestroyRef);

  protected readonly schoolYear = signal<SchoolYearResponse | null>(null);
  protected readonly courses = signal<CourseResponse[]>([]);
  protected readonly selectedCourseId = signal('');
  protected readonly items = signal<EnrollmentResponse[]>([]);
  protected readonly coursesLoading = signal(false);
  protected readonly loading = signal(false);
  protected readonly loadError = signal<string | null>(null);

  protected readonly searchTerm = signal('');
  protected readonly searchControl = new FormControl('', { nonNullable: true });
  protected readonly courseControl = new FormControl('', { nonNullable: true });
  /** Cancela la búsqueda en vuelo cuando Cambia el curso o el término. */
  private readonly filterChanged = new Subject<void>();

  protected readonly singleCourse = computed(() => this.courses().length === 1);
  protected readonly selectedCourse = computed(
    () => this.courses().find((course) => course.id === this.selectedCourseId()) ?? null,
  );
  protected readonly courseOptions = computed<SelectOption[]>(() =>
    this.courses().map((course) => ({
      value: course.id,
      label: courseSectionBadge(course.academic_level?.name, course.section),
    })),
  );
  protected readonly courseLabel = computed(() => {
    const course = this.selectedCourse();
    return course ? courseSectionBadge(course.academic_level?.name, course.section) : '';
  });
  protected readonly capacityLabel = computed(() => {
    const course = this.selectedCourse();
    return course ? `${course.enrolled_count ?? 0} / ${course.max_capacity} estudiantes` : '';
  });
  protected readonly yearLabel = computed(
    () => this.schoolYear()?.name ?? 'Año escolar vigente',
  );

  protected readonly isEmpty = computed(
    () =>
      this.items().length === 0 &&
      !this.loading() &&
      !this.loadError() &&
      this.searchTerm().trim().length === 0,
  );
  protected readonly hasNoMatches = computed(
    () => this.searchTerm().trim().length > 0 && this.items().length === 0 && !this.loading(),
  );

  constructor() {
    this.searchControl.valueChanges
      .pipe(debounceTime(300), distinctUntilChanged(), takeUntilDestroyed(this.destroyRef))
      .subscribe((value) => {
        this.searchTerm.set(value.trim());
        this.loadEnrollments();
      });

    this.courseControl.valueChanges
      .pipe(distinctUntilChanged(), takeUntilDestroyed(this.destroyRef))
      .subscribe((courseId) => {
        this.selectedCourseId.set(courseId);
        this.searchControl.setValue('', { emitEvent: false });
        this.searchTerm.set('');
        this.loadEnrollments();
      });
  }

  ngOnInit(): void {
    this.loadCourses();
  }

  /** Año activo con fallback: sin año resuelto se consultan todos los cursos. */
  private loadCourses(): void {
    this.coursesLoading.set(true);
    this.loadError.set(null);
    this.academicCalendar
      .listSchoolYears({ status: 'active', page: 1, page_size: 10 })
      .pipe(
        map((page) => page.items.find((year) => year.status === 'active') ?? page.items[0] ?? null),
        catchError(() => of(null)),
        takeUntilDestroyed(this.destroyRef),
      )
      .subscribe((year) => {
        this.schoolYear.set(year);
        this.loadGuideCourses(year?.id);
      });
  }

  private loadGuideCourses(schoolYearId: string | undefined): void {
    fetchAllPages((page) =>
      this.enrollment.listCourses({
        ...(schoolYearId ? { school_year_id: schoolYearId } : {}),
        page,
      }),
    )
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (all) => {
          const employeeId = this.session.user()?.employee_id;
          const guides = all
            .filter((course) => !!employeeId && course.homeroom_teacher_id === employeeId)
            .sort(
              (a, b) =>
                (a.academic_level?.level_number ?? 0) - (b.academic_level?.level_number ?? 0) ||
                a.section.localeCompare(b.section, 'es'),
            );
          this.courses.set(guides);
          const current = guides.find((course) => course.id === this.selectedCourseId()) ?? guides[0];
          this.selectedCourseId.set(current?.id ?? '');
          this.courseControl.setValue(current?.id ?? '', { emitEvent: false });
          this.coursesLoading.set(false);
          this.loadEnrollments();
        },
        error: (err: unknown) => this.fail(err),
      });
  }

  /** Búsqueda `?q=` íntegramente en servidor, sin filtrado en cliente. */
  private loadEnrollments(): void {
    const courseId = this.selectedCourseId();
    if (!courseId) {
      this.items.set([]);
      this.loading.set(false);
      return;
    }
    this.filterChanged.next();
    this.loading.set(true);
    this.loadError.set(null);
    const q = this.searchTerm().trim();
    fetchAllPages((page) =>
      this.enrollment.listEnrollments({
        course_id: courseId,
        ...(this.schoolYear()?.id ? { school_year_id: this.schoolYear()?.id } : {}),
        ...(q ? { q } : {}),
        page,
      }),
    )
      .pipe(takeUntil(this.filterChanged), takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (all) => {
          this.items.set(
            [...all].sort((a, b) =>
              this.studentName(a).localeCompare(this.studentName(b), 'es'),
            ),
          );
          this.loading.set(false);
        },
        error: (err: unknown) => this.fail(err),
      });
  }

  private fail(err: unknown): void {
    this.loading.set(false);
    this.coursesLoading.set(false);
    this.loadError.set(getApiErrorStatus(err) === 0 ? LAN_ERROR : getApiErrorMessage(err, 'No se pudo cargar tu curso.'));
  }

  /** Reintento accionable ante un error de red o del servidor. */
  protected retry(): void {
    this.loadCourses();
  }

  protected clearSearch(): void {
    this.searchControl.setValue('', { emitEvent: false });
    this.searchTerm.set('');
    this.loadEnrollments();
  }

  protected studentCode(e: EnrollmentResponse): string {
    return e.student?.student_code ?? '—';
  }

  protected studentName(e: EnrollmentResponse): string {
    return personDisplayName(e.student?.first_names, e.student?.last_names, 'Estudiante');
  }

  protected statusLabel(e: EnrollmentResponse): string {
    return enrollmentStatusLabel(e.status);
  }

  protected statusTone(e: EnrollmentResponse): string {
    return enrollmentStatusTone(e.status);
  }

  protected enrollmentDateLabel(e: EnrollmentResponse): string {
    return formatDate(e.enrollment_date);
  }

  protected openReportCard(e: EnrollmentResponse): void {
    void this.router.navigate(['/grading/report-card'], {
      queryParams: { course_id: this.selectedCourseId(), enrollment_id: e.id },
    });
  }
}
