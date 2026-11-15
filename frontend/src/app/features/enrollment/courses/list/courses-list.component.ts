import { Component, DestroyRef, computed, inject, signal } from '@angular/core';
import { RouterLink } from '@angular/router';
import {
  FormControl,
  FormGroup,
  ReactiveFormsModule,
  Validators,
} from '@angular/forms';
import { takeUntilDestroyed } from '@angular/core/rxjs-interop';

import { getApiErrorMessage } from '@core/errors/api-error';
import { Permission, Role } from '@core/auth/permissions';
import { SessionService } from '@core/session/session.service';
import { AcademicCalendarService } from '@features/academic-calendar/academic-calendar.service';
import { EnrollmentService } from '@features/enrollment/enrollment.service';
import { CourseResponse, CreateCourseInput, Page } from '@features/enrollment/enrollment.types';
import { SelectComponent, SelectOption } from '@shared/select/select.component';
import { TextInputComponent } from '@shared/text-input/text-input.component';
import { FormDialogComponent } from '@shared/form-dialog/form-dialog.component';

const PAGE_SIZE = 25;

@Component({
  selector: 'stl-courses-list',
  imports: [
    RouterLink,
    ReactiveFormsModule,
    TextInputComponent,
    SelectComponent,
    FormDialogComponent,
  ],
  templateUrl: './courses-list.component.html',
  styleUrl: './courses-list.component.scss',
})
export class CoursesListComponent {
  private readonly enrollment = inject(EnrollmentService);
  private readonly academicCalendar = inject(AcademicCalendarService);
  private readonly session = inject(SessionService);
  private readonly destroyRef = inject(DestroyRef);

  protected readonly items = signal<CourseResponse[]>([]);
  protected readonly page = signal(1);
  protected readonly totalPages = signal(1);
  protected readonly loading = signal(false);
  protected readonly loadError = signal<string | null>(null);
  protected readonly searchTerm = signal('');
  protected readonly searchControl = new FormControl('', { nonNullable: true });

  /** UUID del empleado autenticado cuando el rol es Teacher (filtro homeroom client-side). */
  protected readonly myEmployeeId = computed(() => {
    const role = this.session.role();
    if (role !== Role.Teacher) {
      return null;
    }
    return this.session.user()?.employee_id ?? null;
  });

  protected readonly showHomeroomBanner = computed(() => this.myEmployeeId() !== null);
  protected readonly canCreate = computed(() => this.session.can(Permission.CourseManage));

  /** Si hay employeeId del docente, filtra a los cursos donde es homeroom. */
  protected readonly filtered = computed(() => {
    const myId = this.myEmployeeId();
    const items = this.items();
    const base = myId ? items.filter((c) => c.homeroom_teacher_id === myId) : items;

    const term = this.searchTerm().trim().toLowerCase();
    if (!term) {
      return base;
    }
    return base.filter((c) => {
      const section = c.section ?? '';
      const sy = c.school_year?.name ?? '';
      const al = c.academic_level?.name ?? '';
      return `${section} ${sy} ${al}`.toLowerCase().includes(term);
    });
  });

  protected readonly hasMore = computed(() => this.page() < this.totalPages());
  protected readonly isEmpty = computed(() => this.items().length === 0 && !this.loading() && !this.loadError());
  protected readonly hasNoMatches = computed(
    () => this.searchTerm().trim().length > 0 && this.filtered().length === 0,
  );

  // ── Estado del modal de creación ────────────────────────────

  protected readonly createOpen = signal(false);
  protected readonly createSubmitting = signal(false);
  protected readonly createError = signal<string | null>(null);
  protected readonly createFormId = 'create-course-form';

  protected readonly schoolYearOptions = signal<SelectOption[]>([]);
  protected readonly academicLevelOptions = signal<SelectOption[]>([]);

  protected readonly createForm = new FormGroup({
    school_year_id: new FormControl('', { nonNullable: true, validators: [Validators.required] }),
    academic_level_id: new FormControl('', { nonNullable: true, validators: [Validators.required] }),
    section: new FormControl('', { nonNullable: true, validators: [Validators.required, Validators.maxLength(10)] }),
    max_capacity: new FormControl<number | null>(30, { validators: [Validators.required, Validators.min(1)] }),
  });

  constructor() {
    this.searchControl.valueChanges
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe((value) => {
        this.searchTerm.set(value);
      });

    this.loadPage(1);
  }

  protected loadPage(page: number): void {
    this.loading.set(true);
    this.loadError.set(null);
    this.enrollment
      .listCourses({ page, page_size: PAGE_SIZE })
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (result: Page<CourseResponse>) => {
          this.items.update((current) =>
            page === 1 ? result.items : [...current, ...result.items],
          );
          this.page.set(result.page);
          this.totalPages.set(result.total_pages);
          this.loading.set(false);
        },
        error: (err) => {
          this.loadError.set(getApiErrorMessage(err, 'No se pudieron cargar los cursos.'));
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
    this.searchControl.setValue('');
  }

  protected courseTitle(c: CourseResponse): string {
    const levelName = c.academic_level?.name ?? 'Curso';
    const section = c.section ?? '';
    return `${levelName} ${section}`.trim();
  }

  protected schoolYearLabel(c: CourseResponse): string {
    return c.school_year?.name ?? '—';
  }

  protected levelLabel(c: CourseResponse): string {
    return c.academic_level?.name ?? '—';
  }

  // ── Wizard de creación ──────────────────────────────────────

  protected openCreateDialog(): void {
    this.createError.set(null);
    this.createForm.reset({
      school_year_id: '',
      academic_level_id: '',
      section: '',
      max_capacity: 30,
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
    const input: CreateCourseInput = {
      school_year_id: raw.school_year_id,
      academic_level_id: raw.academic_level_id,
      section: raw.section.trim(),
      max_capacity: raw.max_capacity ?? 30,
    };
    this.enrollment
      .createCourse(input)
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (created) => {
          this.items.update((current) => [created, ...current]);
          this.createSubmitting.set(false);
          this.createOpen.set(false);
        },
        error: (err) => {
          this.createSubmitting.set(false);
          this.createError.set(getApiErrorMessage(err, 'No se pudo crear el curso.'));
        },
      });
  }

  private loadCreateDependencies(): void {
    // Carga primera página de school_years y academic_levels para alimentar
    // los selects. Si el operador necesita más, el modal permite seguir
    // buscando por scroll o, mejor, cargar más cuando se abra.
    this.academicCalendar
      .listSchoolYears({ page: 1, page_size: 50 })
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (page) => {
          this.schoolYearOptions.set(
            page.items.map((sy) => ({ value: sy.id, label: sy.name })),
          );
        },
      });
    this.academicCalendar
      .listAcademicLevels()
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (levels) => {
          this.academicLevelOptions.set(
            [...levels]
              .sort((a, b) => a.level_number - b.level_number)
              .map((al) => ({ value: al.id, label: al.name })),
          );
        },
      });
  }
}
