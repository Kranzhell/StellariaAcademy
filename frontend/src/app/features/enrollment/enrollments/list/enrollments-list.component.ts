import { Component, DestroyRef, computed, inject, signal } from '@angular/core';
import { ActivatedRoute, RouterLink } from '@angular/router';
import {
  FormControl,
  FormGroup,
  ReactiveFormsModule,
  Validators,
} from '@angular/forms';
import { takeUntilDestroyed } from '@angular/core/rxjs-interop';
import {
  EMPTY,
  Subject,
  catchError,
  debounceTime,
  expand,
  reduce,
  switchMap,
  takeUntil,
} from 'rxjs';

import { getApiErrorMessage } from '@core/errors/api-error';
import { Permission, Role } from '@core/auth/permissions';
import { SessionService } from '@core/session/session.service';
import { personDisplayName } from '@core/utils/person-name';
import { AcademicCalendarService } from '@features/academic-calendar/academic-calendar.service';
import { EnrollmentService } from '@features/enrollment/enrollment.service';
import { StudentPickerComponent } from '../student-picker/student-picker.component';
import {
  CourseResponse,
  CreateEnrollmentInput,
  EnrollmentResponse,
  Page,
} from '@features/enrollment/enrollment.types';
import {
  courseLabel,
  courseSectionBadge,
  enrollmentStatusLabel,
  enrollmentStatusTone,
  formatDate,
} from '@features/enrollment/utils/enrollment-presentation';
import { DateInputComponent } from '@shared/date-input/date-input.component';
import { TextInputComponent } from '@shared/text-input/text-input.component';
import { FormDialogComponent } from '@shared/form-dialog/form-dialog.component';
import { IconComponent } from '@shared/icon/icon.component';
import { SectionTabItem, SectionTabsComponent } from '@shared/section-tabs/section-tabs.component';

const PAGE_SIZE = 25;
/** Catálogo del año activo; se pagina hasta agotar todas las páginas. */
const COURSE_PAGE_SIZE = 50;

interface CourseOption {
  readonly value: string;
  readonly label: string;
  readonly disabled: boolean;
}

@Component({
  selector: 'stl-enrollments-list',
  imports: [
    RouterLink,
    ReactiveFormsModule,
    TextInputComponent,
    DateInputComponent,
    FormDialogComponent,
    IconComponent,
    StudentPickerComponent,
    SectionTabsComponent,
  ],
  templateUrl: './enrollments-list.component.html',
  styleUrl: './enrollments-list.component.scss',
})
export class EnrollmentsListComponent {
  protected readonly sectionTabs: readonly SectionTabItem[] = [
    { label: 'Materias', route: '/enrollment/subjects' },
    { label: 'Cursos', route: '/enrollment/courses' },
    { label: 'Asignaciones', route: '/enrollment/teacher-assignments' },
    { label: 'Matrículas', route: '/enrollment/enrollments' },
  ];

  private readonly enrollment = inject(EnrollmentService);
  private readonly academicCalendar = inject(AcademicCalendarService);
  private readonly session = inject(SessionService);
  private readonly route = inject(ActivatedRoute);
  private readonly destroyRef = inject(DestroyRef);

  /// Curso pedido por query param (`?course_id=…`) al llegar desde la ficha
  /// del curso; se preselecciona al abrir el modal de alta.
  private readonly preselectedCourseId = this.route.snapshot.queryParamMap.get('course_id');

  protected readonly items = signal<EnrollmentResponse[]>([]);
  protected readonly page = signal(1);
  protected readonly totalPages = signal(1);
  protected readonly loading = signal(false);
  protected readonly loadError = signal<string | null>(null);
  protected readonly searchTerm = signal('');
  protected readonly searchControl = new FormControl('', { nonNullable: true });
  /** Cancela la petición en vuelo cuando cambia la búsqueda. */
  private readonly filterChanged = new Subject<void>();

  protected readonly isTeacher = computed(() => this.session.role() === Role.Teacher);
  protected readonly canCreate = computed(() => this.session.can(Permission.EnrollmentManage));

  protected readonly hasMore = computed(() => this.page() < this.totalPages());
  protected readonly isEmpty = computed(
    () =>
      this.items().length === 0 &&
      !this.loading() &&
      !this.loadError() &&
      this.searchTerm().trim().length === 0,
  );
  protected readonly hasNoMatches = computed(
    () =>
      this.searchTerm().trim().length > 0 && this.items().length === 0 && !this.loading(),
  );

  // ── Estado del modal crear matrícula ──────────────────────────

  protected readonly createOpen = signal(false);
  protected readonly createSubmitting = signal(false);
  protected readonly createError = signal<string | null>(null);
  protected readonly createFormId = 'create-enrollment-form';
  protected readonly courseOptions = signal<CourseOption[]>([]);
  protected readonly optionsLoading = signal(false);
  protected readonly optionsError = signal<string | null>(null);

  protected readonly createForm = new FormGroup({
    student_id: new FormControl('', { nonNullable: true, validators: [Validators.required] }),
    course_id: new FormControl('', { nonNullable: true, validators: [Validators.required] }),
    enrollment_date: new FormControl('', { nonNullable: true }),
  });

  constructor() {
    this.searchControl.valueChanges
      .pipe(debounceTime(300), takeUntilDestroyed(this.destroyRef))
      .subscribe((value) => {
        this.searchTerm.set(value.trim());
        this.reload();
      });

    this.loadPage(1);
  }

  /** Reinicia la paginación y descarta la primera página en vuelo. */
  private reload(): void {
    this.filterChanged.next();
    this.items.set([]);
    this.page.set(1);
    this.totalPages.set(1);
    this.loadPage(1);
  }

  protected loadPage(page: number): void {
    this.loading.set(true);
    this.loadError.set(null);
    const q = this.searchTerm().trim();
    this.enrollment
      .listEnrollments({ page, page_size: PAGE_SIZE, ...(q ? { q } : {}) })
      .pipe(takeUntil(this.filterChanged), takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (result: Page<EnrollmentResponse>) => {
          this.items.update((current) =>
            page === 1 ? result.items : [...current, ...result.items],
          );
          this.page.set(result.page);
          this.totalPages.set(result.total_pages);
          this.loading.set(false);
        },
        error: (err) => {
          this.loadError.set(getApiErrorMessage(err, 'No se pudieron cargar las matrículas.'));
          this.loading.set(false);
        },
      });
  }
  protected retryLoad(): void {
    this.loadError.set(null);
    this.loadPage(1);
  }


  protected loadMore(): void {
    if (this.hasMore() && !this.loading()) {
      this.loadPage(this.page() + 1);
    }
  }

  protected clearSearch(): void {
    this.searchControl.setValue('', { emitEvent: false });
    this.searchTerm.set('');
    this.reload();
  }

  protected studentCode(e: EnrollmentResponse): string {
    return e.student?.student_code ?? '—';
  }

  protected studentName(e: EnrollmentResponse): string {
    return personDisplayName(
      e.student?.first_names,
      e.student?.last_names,
      e.student?.student_code ?? 'Estudiante',
    );
  }

  protected courseLabel(e: EnrollmentResponse): string {
    return courseLabel(e.course);
  }

  protected schoolYearLabel(e: EnrollmentResponse): string {
    return e.course?.school_year_name ?? '—';
  }

  protected sectionLabel(e: EnrollmentResponse): string {
    return e.course?.section ?? '—';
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

  // ── Wizard de creación ──────────────────────────────────────

  protected openCreateDialog(): void {
    this.createError.set(null);
    this.createForm.reset({
      student_id: '',
      course_id: '',
      enrollment_date: '',
    });
    this.loadCreateDependencies();
    this.createOpen.set(true);
  }

  protected closeCreateDialog(): void {
    this.createOpen.set(false);
  }

  protected submitCreate(): void {
    if (this.createForm.invalid) {
      this.createForm.markAllAsTouched();
      return;
    }
    this.createSubmitting.set(true);
    this.createError.set(null);
    const raw = this.createForm.getRawValue();
    const input: CreateEnrollmentInput = {
      student_id: raw.student_id,
      course_id: raw.course_id,
      enrollment_date: raw.enrollment_date || undefined,
    };
    this.enrollment
      .createEnrollment(input)
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (created) => {
          this.items.update((current) => [created, ...current]);
          this.createSubmitting.set(false);
          this.createOpen.set(false);
        },
        error: (err) => {
          this.createSubmitting.set(false);
          this.createError.set(getApiErrorMessage(err, 'No se pudo crear la matrícula.'));
        },
      });
  }

  /**
   * Carga el año activo y sus cursos. El buscador de estudiantes hace su propia
   * petición (`GET /students?q=`) con debounce; aquí solo se prepara el
   * selector de cursos, que queda acotado al año escolar vigente.
   */
  private loadCreateDependencies(): void {
    this.optionsLoading.set(true);
    this.optionsError.set(null);
    this.courseOptions.set([]);

    this.academicCalendar
      .listSchoolYears({ status: 'active', page: 1, page_size: 10 })
      .pipe(
        switchMap((page) => {
          const activeYear = page.items[0];
          if (!activeYear) {
            this.optionsError.set(
              'No hay un año escolar activo. Activa uno en Calendario académico antes de matricular.',
            );
            this.optionsLoading.set(false);
            return EMPTY;
          }
          return this.fetchCoursesForYear(activeYear.id);
        }),
        catchError((err) => {
          this.optionsError.set(
            getApiErrorMessage(err, 'No se pudieron cargar los cursos del año escolar activo.'),
          );
          this.optionsLoading.set(false);
          return EMPTY;
        }),
        takeUntilDestroyed(this.destroyRef),
      )
      .subscribe((courses) => {
        const options: CourseOption[] = courses.map((course) => {
          const enrolled = course.enrolled_count ?? 0;
          return {
            value: course.id,
            label: `${courseSectionBadge(course.academic_level?.name, course.section)} · ${enrolled}/${course.max_capacity} cupos`,
            disabled: enrolled >= course.max_capacity,
          };
        });
        this.courseOptions.set(options);
        // El query param solo manda si el curso existe en el año activo y
        // todavía tiene cupo; en caso contrario se limpia.
        const preselected = this.preselectedCourseId;
        this.createForm.controls.course_id.setValue(
          preselected && options.some((option) => option.value === preselected && !option.disabled)
            ? preselected
            : '',
        );
        this.optionsLoading.set(false);
      });
  }

  private fetchCoursesForYear(schoolYearId: string) {
    return this.enrollment
      .listCourses({ school_year_id: schoolYearId, page: 1, page_size: COURSE_PAGE_SIZE })
      .pipe(
        expand((page) =>
          page.page < page.total_pages
            ? this.enrollment.listCourses({
                school_year_id: schoolYearId,
                page: page.page + 1,
                page_size: COURSE_PAGE_SIZE,
              })
            : EMPTY,
        ),
        reduce((all: CourseResponse[], page: Page<CourseResponse>) => [...all, ...page.items], []),
      );
  }
}
