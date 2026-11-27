import { Component, DestroyRef, computed, inject, signal } from '@angular/core';
import { ActivatedRoute, Router } from '@angular/router';
import { FormControl, FormGroup, ReactiveFormsModule, Validators } from '@angular/forms';
import { takeUntilDestroyed } from '@angular/core/rxjs-interop';
import { Subject, debounceTime, forkJoin, of, takeUntil } from 'rxjs';
import { catchError } from 'rxjs/operators';

import { getApiErrorMessage } from '@core/errors/api-error';
import { fetchAllPages } from '@core/utils/fetch-all-pages.util';
import { Permission } from '@core/auth/permissions';
import { SessionService } from '@core/session/session.service';
import { personDisplayName } from '@core/utils/person-name';
import { AcademicCalendarService } from '@features/academic-calendar/academic-calendar.service';
import { EnrollmentService } from '@features/enrollment/enrollment.service';
import {
  EmployeeSummary,
  SpecialistAssignmentResponse,
  SubjectResponse,
} from '@features/enrollment/enrollment.types';
import { SelectComponent, SelectOption } from '@shared/select/select.component';
import { TextInputComponent } from '@shared/text-input/text-input.component';
import { FormDialogComponent } from '@shared/form-dialog/form-dialog.component';
import { ConfirmDialogComponent } from '@shared/confirm-dialog/confirm-dialog.component';
import { ToastService } from '@shared/toast/toast.service';
import { IconComponent } from '@shared/icon/icon.component';

const PAGE_SIZE = 50;

@Component({
  selector: 'stl-teacher-assignments-list',
  imports: [
    ReactiveFormsModule,
    TextInputComponent,
    SelectComponent,
    FormDialogComponent,
    ConfirmDialogComponent,
    IconComponent,
  ],
  templateUrl: './teacher-assignments-list.component.html',
  styleUrl: './teacher-assignments-list.component.scss',
})
export class TeacherAssignmentsListComponent {

  private readonly enrollment = inject(EnrollmentService);
  private readonly academicCalendar = inject(AcademicCalendarService);
  private readonly route = inject(ActivatedRoute);
  private readonly router = inject(Router);
  private readonly session = inject(SessionService);
  private readonly destroyRef = inject(DestroyRef);
  private readonly toast = inject(ToastService);
  /** Empleado del deep-link; se consume en la primera apertura del modal. */
  private deepLinkEmployeeId: string | null = null;

  protected readonly canManage = computed(() =>
    this.session.can(Permission.TeacherAssignmentManage),
  );

  protected readonly items = signal<SpecialistAssignmentResponse[]>([]);
  protected readonly loading = signal(false);
  protected readonly loadError = signal<string | null>(null);
  protected readonly searchTerm = signal('');
  protected readonly searchControl = new FormControl('', { nonNullable: true });
  /** Cancela la petición en vuelo cuando cambia la búsqueda o el año. */
  private readonly filterChanged = new Subject<void>();

  /// Año escolar visible: especialistas del año seleccionado.
  protected readonly yearControl = new FormControl('', { nonNullable: true });
  protected readonly yearOptions = signal<SelectOption[]>([]);
  protected readonly selectedYear = signal('');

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

  // ── Modal de asignación ─────────────────────────────────────

  protected readonly createOpen = signal(false);
  protected readonly createSubmitting = signal(false);
  protected readonly createError = signal<string | null>(null);
  protected readonly createFormId = 'create-specialist-form';
  protected readonly subjectOptions = signal<SelectOption[]>([]);
  protected readonly teacherOptions = signal<SelectOption[]>([]);
  protected readonly optionsLoading = signal(false);

  protected readonly createForm = new FormGroup({
    school_year_id: new FormControl('', { nonNullable: true, validators: [Validators.required] }),
    subject_id: new FormControl('', { nonNullable: true, validators: [Validators.required] }),
    employee_id: new FormControl('', { nonNullable: true, validators: [Validators.required] }),
  });

  // ── Confirmación de baja ────────────────────────────────────

  protected readonly deleteOpen = signal(false);
  protected readonly deleteSubmitting = signal(false);
  protected readonly deleteError = signal<string | null>(null);
  protected readonly deleting = signal<SpecialistAssignmentResponse | null>(null);

  constructor() {
    this.deepLinkEmployeeId = this.route.snapshot.queryParamMap.get('employee_id');

    this.searchControl.valueChanges
      .pipe(debounceTime(300), takeUntilDestroyed(this.destroyRef))
      .subscribe((value) => {
        this.searchTerm.set(value.trim());
        this.reload();
      });

    this.yearControl.valueChanges
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe((yearId) => {
        this.selectedYear.set(yearId);
        this.loadSpecialists(yearId);
      });

    this.createForm.controls.school_year_id.valueChanges
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe((yearId) => this.loadCreateOptions(yearId));

    this.loadYears();
  }

  protected readOnlyHint(): string {
    return this.canManage()
      ? 'Un especialista imparte una sola materia en todo el año.'
      : 'Vista de solo lectura: tu rol no administra asignaciones.';
  }

  protected employeeName(employee: EmployeeSummary): string {
    return personDisplayName(
      employee.first_names,
      employee.last_names,
      employee.employee_code ?? 'Docente',
    );
  }

  protected employeeCode(employee: EmployeeSummary): string {
    return employee.employee_code ?? '—';
  }

  protected courseCountLabel(item: SpecialistAssignmentResponse): string {
    return item.course_subjects === 1
      ? '1 sección'
      : `${item.course_subjects} secciones`;
  }

  protected clearSearch(): void {
    this.searchControl.setValue('', { emitEvent: false });
    this.searchTerm.set('');
    this.reload();
  }

  protected retryLoad(): void {
    this.loadError.set(null);
    this.loadSpecialists(this.selectedYear());
  }

  /** Reinicia el listado del año con el término vigente, descartando la petición en vuelo. */
  private reload(): void {
    this.filterChanged.next();
    this.items.set([]);
    this.loadSpecialists(this.selectedYear());
  }

  // ── Carga ──────────────────────────────────────────────────

  private loadYears(): void {
    this.academicCalendar
      .listSchoolYears({ page: 1, page_size: PAGE_SIZE })
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (page) => {
          const selectable = page.items.filter((year) => year.status !== 'closed');
          this.yearOptions.set(
            selectable.map((year) => ({ value: year.id, label: year.name })),
          );
          const preferred =
            selectable.find((year) => year.status === 'active') ?? selectable[0];
          if (preferred) {
            this.yearControl.setValue(preferred.id);
          }
        },
        error: () => {
          this.yearOptions.set([]);
          this.loadError.set('No se pudieron cargar los años escolares.');
        },
      });
  }

  private loadSpecialists(yearId: string): void {
    if (!yearId) {
      this.items.set([]);
      return;
    }
    this.loading.set(true);
    this.loadError.set(null);
    const q = this.searchTerm().trim();
    this.enrollment
      .listSpecialistAssignments({
        school_year_id: yearId,
        page: 1,
        page_size: PAGE_SIZE,
        ...(q ? { q } : {}),
      })
      .pipe(takeUntil(this.filterChanged), takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (page) => {
          this.items.set(page.items);
          this.loading.set(false);
        },
        error: (err) => {
          this.items.set([]);
          this.loadError.set(
            getApiErrorMessage(err, 'No se pudieron cargar los especialistas del año.'),
          );
          this.loading.set(false);
        },
      });
  }

  // ── Crear ──────────────────────────────────────────────────

  protected openCreateDialog(): void {
    this.createError.set(null);
    // Deep-link desde el alta de docente: preselecciona una sola vez y limpia
    // la URL para que reabrir el modal no repita el mismo empleado.
    const preselectedEmployeeId = this.deepLinkEmployeeId ?? '';
    this.deepLinkEmployeeId = null;
    if (preselectedEmployeeId) {
      void this.router
        .navigate([], {
          relativeTo: this.route,
          queryParams: { employee_id: null },
          queryParamsHandling: 'merge',
          replaceUrl: true,
        })
        .catch(() => undefined);
    }
    this.createForm.reset({
      school_year_id: this.selectedYear(),
      subject_id: '',
      employee_id: preselectedEmployeeId,
    });
    this.createOpen.set(true);
  }

  protected closeCreateDialog(): void {
    this.createOpen.set(false);
  }

  private loadCreateOptions(yearId: string): void {
    if (!yearId) {
      this.subjectOptions.set([]);
      this.teacherOptions.set([]);
      return;
    }
    this.optionsLoading.set(true);
    forkJoin({
      subjects: fetchAllPages((page: number) =>
        this.enrollment.listSubjects({ is_specialty: true, page }),
      ).pipe(catchError(() => of<SubjectResponse[]>([]))),
      teachers: this.enrollment
        .availableTeachers({ school_year_id: yearId, for: 'specialist' })
        .pipe(catchError(() => of<EmployeeSummary[]>([]))),
      // El año del modal puede diferir del año listado: consultar sus propias
      // asignaciones evita filtrar con `this.items()` del año equivocado.
      assigned: fetchAllPages((page: number) =>
        this.enrollment.listSpecialistAssignments({
          school_year_id: yearId,
          page,
          page_size: PAGE_SIZE,
        }),
      ).pipe(catchError(() => of<SpecialistAssignmentResponse[]>([]))),
    })
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe(({ subjects, teachers, assigned }) => {
        const assignedIds = new Set(assigned.map((item) => item.subject.id));
        this.subjectOptions.set(
          subjects
            .filter((subject) => subject.is_specialty && !assignedIds.has(subject.id))
            .map((subject) => ({
              value: subject.id,
              label: subject.code ? `${subject.code} · ${subject.name}` : subject.name,
            })),
        );
        this.teacherOptions.set(
          teachers.map((employee) => ({
            value: employee.id,
            label: `${this.employeeName(employee)} (${this.employeeCode(employee)})`,
          })),
        );
        this.optionsLoading.set(false);
      });
  }

  protected submitCreate(): void {
    if (this.optionsLoading()) {
      return;
    }
    if (this.createForm.invalid) {
      this.createForm.markAllAsTouched();
      return;
    }
    const raw = this.createForm.getRawValue();
    this.createSubmitting.set(true);
    this.createError.set(null);
    this.enrollment
      .createSpecialistAssignment({
        school_year_id: raw.school_year_id,
        subject_id: raw.subject_id,
        employee_id: raw.employee_id,
      })
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (created) => {
          this.createSubmitting.set(false);
          this.createOpen.set(false);
          this.toast.success(
            `${created.subject.name} asignada a ${this.courseCountLabel(created)}.`,
          );
          if (this.selectedYear() !== raw.school_year_id) {
            this.yearControl.setValue(raw.school_year_id);
          } else {
            this.loadSpecialists(raw.school_year_id);
          }
        },
        error: (err) => {
          this.createSubmitting.set(false);
          this.createError.set(getApiErrorMessage(err, 'No se pudo asignar el especialista.'));
        },
      });
  }

  // ── Quitar ─────────────────────────────────────────────────

  protected openDeleteDialog(item: SpecialistAssignmentResponse): void {
    this.deleteError.set(null);
    this.deleting.set(item);
    this.deleteOpen.set(true);
  }

  protected closeDeleteDialog(): void {
    this.deleteOpen.set(false);
  }

  protected confirmDelete(): void {
    const item = this.deleting();
    const yearId = this.selectedYear();
    if (!item || !yearId) return;
    this.deleteSubmitting.set(true);
    this.deleteError.set(null);
    this.enrollment
      .deleteSpecialistAssignment({
        school_year_id: yearId,
        subject_id: item.subject.id,
        employee_id: item.employee.id,
      })
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: () => {
          this.deleteSubmitting.set(false);
          this.deleteOpen.set(false);
          this.toast.success('Asignación de especialista retirada.');
          this.loadSpecialists(yearId);
        },
        error: (err) => {
          this.deleteSubmitting.set(false);
          this.deleteError.set(
            getApiErrorMessage(err, 'No se pudo quitar la asignación.'),
          );
        },
      });
  }
}
