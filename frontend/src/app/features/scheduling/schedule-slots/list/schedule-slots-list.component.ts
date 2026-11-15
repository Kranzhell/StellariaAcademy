import { Component, DestroyRef, computed, inject, signal } from '@angular/core';
import { RouterLink } from '@angular/router';
import {
  FormControl,
  FormGroup,
  ReactiveFormsModule,
  Validators,
} from '@angular/forms';
import { takeUntilDestroyed } from '@angular/core/rxjs-interop';

import { getApiErrorCode, getApiErrorMessage } from '@core/errors/api-error';
import { Permission } from '@core/auth/permissions';
import { SessionService } from '@core/session/session.service';
import { AcademicCalendarService } from '@features/academic-calendar/academic-calendar.service';
import { EnrollmentService } from '@features/enrollment/enrollment.service';
import {
  CourseResponse,
  CourseSubjectResponse,
  TeacherAssignmentResponse,
} from '@features/enrollment/enrollment.types';
import { SchedulingService } from '@features/scheduling/scheduling.service';
import {
  ClassroomResponse,
  CreateScheduleSlotInput,
  DAY_OF_WEEK_LABEL,
  Page,
  ScheduleSlotResponse,
  scheduleOverlapCopy,
} from '@features/scheduling/scheduling.types';
import {
  dayOfWeekLabel,
  timeLabel,
} from '@features/scheduling/utils/scheduling-presentation';
import { SelectComponent, SelectOption } from '@shared/select/select.component';
import { TextInputComponent } from '@shared/text-input/text-input.component';
import { WizardFormDialogComponent } from '@shared/wizard-form-dialog/wizard-form-dialog.component';
import { WizardStep } from '@shared/wizard-steps/wizard-steps.component';

const DAY_OF_WEEK_OPTIONS: ReadonlyArray<SelectOption> = [
  { value: '1', label: DAY_OF_WEEK_LABEL[1] },
  { value: '2', label: DAY_OF_WEEK_LABEL[2] },
  { value: '3', label: DAY_OF_WEEK_LABEL[3] },
  { value: '4', label: DAY_OF_WEEK_LABEL[4] },
  { value: '5', label: DAY_OF_WEEK_LABEL[5] },
  { value: '6', label: DAY_OF_WEEK_LABEL[6] },
  { value: '7', label: DAY_OF_WEEK_LABEL[7] },
];

const STEPS: ReadonlyArray<WizardStep> = [
  { id: 'when', label: 'Año y curso' },
  { id: 'who', label: 'Materia y docente' },
  { id: 'where', label: 'Aula y horario' },
];

const FIELDS_BY_STEP: ReadonlyArray<ReadonlyArray<string>> = [
  ['school_year_id', 'course_id'],
  ['course_subject_id', 'teacher_assignment_id'],
  ['day_of_week', 'starts_at', 'ends_at'],
];

@Component({
  selector: 'stl-schedule-slots-list',
  imports: [
    RouterLink,
    ReactiveFormsModule,
    TextInputComponent,
    SelectComponent,
    WizardFormDialogComponent,
  ],
  templateUrl: './schedule-slots-list.component.html',
  styleUrl: './schedule-slots-list.component.scss',
})
export class ScheduleSlotsListComponent {
  private readonly scheduling = inject(SchedulingService);
  private readonly academicCalendar = inject(AcademicCalendarService);
  private readonly enrollment = inject(EnrollmentService);
  private readonly destroyRef = inject(DestroyRef);
  private readonly session = inject(SessionService);

  protected readonly canManage = computed(() => this.session.can(Permission.ScheduleManage));

  protected readonly items = signal<ScheduleSlotResponse[]>([]);
  protected readonly page = signal(1);
  protected readonly totalPages = signal(0);
  protected readonly loading = signal(false);
  protected readonly loadError = signal<string | null>(null);
  protected readonly searchTerm = signal('');
  protected readonly searchControl = new FormControl('', { nonNullable: true });

  protected readonly hasMore = computed(() => this.page() < this.totalPages());
  protected readonly isEmpty = computed(() => this.items().length === 0 && !this.loading() && !this.loadError());
  protected readonly hasNoMatches = computed(
    () => this.searchTerm().trim().length > 0 && this.filtered().length === 0,
  );

  /** Filtra client-side por día, aula, sección y nombre del año escolar. */
  protected readonly filtered = computed(() => {
    const term = this.searchTerm().trim().toLowerCase();
    if (!term) {
      return this.items();
    }
    return this.items().filter((s) => {
      const day = dayOfWeekLabel(s.day_of_week);
      const classroom = s.classroom?.code ?? '';
      const section = s.course?.section ?? '';
      const sy = s.school_year?.name ?? '';
      return `${day} ${classroom} ${section} ${sy}`.toLowerCase().includes(term);
    });
  });

  // ── Estado del modal crear (wizard 3 pasos) ────────────

  protected readonly createOpen = signal(false);
  protected readonly createSubmitting = signal(false);
  protected readonly createError = signal<string | null>(null);
  protected readonly createFormId = 'create-schedule-slot-form';
  protected readonly currentStep = signal(0);
  protected readonly steps = STEPS;
  protected readonly dayOfWeekOptions = DAY_OF_WEEK_OPTIONS;

  protected readonly schoolYearOptions = signal<SelectOption[]>([]);
  protected readonly termOptions = signal<SelectOption[]>([]);
  protected readonly courseOptions = signal<SelectOption[]>([]);
  protected readonly courseSubjectOptions = signal<SelectOption[]>([]);
  protected readonly teacherAssignmentOptions = signal<SelectOption[]>([]);
  protected readonly classroomOptions = signal<SelectOption[]>([]);

  protected readonly createForm = new FormGroup({
    school_year_id: new FormControl('', { nonNullable: true, validators: [Validators.required] }),
    term_id: new FormControl(''),
    course_id: new FormControl('', { nonNullable: true, validators: [Validators.required] }),
    course_subject_id: new FormControl('', { nonNullable: true, validators: [Validators.required] }),
    teacher_assignment_id: new FormControl('', { nonNullable: true, validators: [Validators.required] }),
    classroom_id: new FormControl(''),
    day_of_week: new FormControl<string>('1', { nonNullable: true, validators: [Validators.required] }),
    starts_at: new FormControl('08:00', { nonNullable: true, validators: [Validators.required] }),
    ends_at: new FormControl('09:00', { nonNullable: true, validators: [Validators.required] }),
  });

  constructor() {
    this.searchControl.valueChanges
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe((value) => {
        this.searchTerm.set(value);
      });

    this.loadPage(1);

    // Carga lazy de dependencias: al cambiar el año escolar se cargan los
    // lapsos, al cambiar el curso se cargan sus materias, al cambiar la
    // materia se cargan las asignaciones de docente activas.
    this.createForm.controls.school_year_id.valueChanges
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe((syId) => {
        this.createForm.controls.term_id.setValue('', { emitEvent: false });
        this.termOptions.set([]);
        if (syId) this.loadTermsForYear(syId);
      });

    this.createForm.controls.course_id.valueChanges
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe((courseId) => {
        this.createForm.controls.course_subject_id.setValue('', { emitEvent: false });
        this.createForm.controls.teacher_assignment_id.setValue('', { emitEvent: false });
        this.courseSubjectOptions.set([]);
        this.teacherAssignmentOptions.set([]);
        if (courseId) this.loadCourseSubjects(courseId);
      });

    this.createForm.controls.course_subject_id.valueChanges
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe((csId) => {
        this.createForm.controls.teacher_assignment_id.setValue('', { emitEvent: false });
        this.teacherAssignmentOptions.set([]);
        if (csId) this.loadTeacherAssignments(csId);
      });
  }

  protected loadPage(page: number): void {
    this.loading.set(true);
    this.loadError.set(null);
    this.scheduling
      .listScheduleSlots({ page, page_size: 25 })
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (result: Page<ScheduleSlotResponse>) => {
          this.items.update((current) =>
            page === 1 ? result.items : [...current, ...result.items],
          );
          this.page.set(result.page);
          this.totalPages.set(result.total_pages);
          this.loading.set(false);
        },
        error: (err) => {
          this.loadError.set(getApiErrorMessage(err, 'No se pudieron cargar los bloques horarios.'));
          this.loading.set(false);
        },
      });
  }
  protected retryLoad(): void {
    this.loadError.set(null);
    this.loadPage(1);
  }


  protected loadMore(): void {
    if (this.hasMore()) {
      this.loadPage(this.page() + 1);
    }
  }

  protected clearSearch(): void {
    this.searchControl.setValue('');
  }

  protected slotLabel(s: ScheduleSlotResponse): string {
    return `${dayOfWeekLabel(s.day_of_week)} · ${timeLabel(s.starts_at)}–${timeLabel(s.ends_at)}`;
  }

  protected classroomLabel(s: ScheduleSlotResponse): string {
    return s.classroom?.code ?? 'Sin aula';
  }

  protected courseLabel(s: ScheduleSlotResponse): string {
    return s.course?.section ?? '—';
  }

  // ── Wizard de creación ──────────────────────────────────

  protected openCreateDialog(): void {
    this.createError.set(null);
    this.currentStep.set(0);
    this.createForm.reset({
      school_year_id: '',
      term_id: '',
      course_id: '',
      course_subject_id: '',
      teacher_assignment_id: '',
      classroom_id: '',
      day_of_week: '1',
      starts_at: '08:00',
      ends_at: '09:00',
    });
    this.courseSubjectOptions.set([]);
    this.teacherAssignmentOptions.set([]);
    this.termOptions.set([]);
    this.loadCreateDependencies();
    this.createOpen.set(true);
  }

  protected closeCreateDialog(): void {
    this.createOpen.set(false);
  }

  protected onNext(): void {
    if (!this.validateCurrentStep()) return;
    this.currentStep.update((n) => Math.min(n + 1, this.steps.length - 1));
  }

  protected onPrevious(): void {
    this.currentStep.update((n) => Math.max(n - 1, 0));
  }

  private validateCurrentStep(): boolean {
    const fields = FIELDS_BY_STEP[this.currentStep()] ?? [];
    const allValid = fields.every((name) => this.createForm.get(name)?.valid);
    if (!allValid) {
      fields.forEach((name) => this.createForm.get(name)?.markAsTouched());
    }
    return allValid;
  }

  protected submitCreate(): void {
    if (this.createForm.invalid) {
      this.createForm.markAllAsTouched();
      return;
    }
    this.createSubmitting.set(true);
    this.createError.set(null);
    const raw = this.createForm.getRawValue();
    const input: CreateScheduleSlotInput = {
      term_id: raw.term_id || undefined,
      course_id: raw.course_id,
      course_subject_id: raw.course_subject_id,
      teacher_assignment_id: raw.teacher_assignment_id,
      classroom_id: raw.classroom_id || undefined,
      day_of_week: Number(raw.day_of_week),
      starts_at: raw.starts_at,
      ends_at: raw.ends_at,
    };
    this.scheduling
      .createScheduleSlot(input)
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (created) => {
          this.items.update((current) => [created, ...current]);
          this.createSubmitting.set(false);
          this.createOpen.set(false);
        },
        error: (err) => {
          this.createSubmitting.set(false);
          const code = getApiErrorCode(err);
          const msg = code ? scheduleOverlapCopy(code) : 'No se pudo crear el bloque horario.';
          this.createError.set(msg);
        },
      });
  }

  private loadCreateDependencies(): void {
    this.academicCalendar
      .listSchoolYears({ page: 1, page_size: 50 })
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (page) => {
          this.schoolYearOptions.set(page.items.map((sy) => ({ value: sy.id, label: sy.name })));
        },
      });
    this.enrollment
      .listCourses({ page: 1, page_size: 100 })
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (page) => {
          this.courseOptions.set(
            page.items.map((c) => ({
              value: c.id,
              label: `${c.academic_level?.name ?? 'Curso'} — Sección ${c.section}`,
            })),
          );
        },
      });
    this.scheduling
      .listClassrooms({ page: 1, page_size: 100 })
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (page: Page<ClassroomResponse>) => {
          this.classroomOptions.set(
            page.items.map((cl) => ({ value: cl.id, label: cl.code })),
          );
        },
      });
  }

  private loadTermsForYear(schoolYearId: string): void {
    this.academicCalendar
      .listTerms(schoolYearId)
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (terms) => {
          this.termOptions.set(
            terms.map((t) => ({
              value: t.id,
              label: t.name ?? `Lapso ${t.term_number}`,
            })),
          );
        },
      });
  }

  private loadCourseSubjects(courseId: string): void {
    this.enrollment
      .listCourseSubjects(courseId, { page: 1, page_size: 100 })
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (page) => {
          this.courseSubjectOptions.set(
            page.items.map((cs) => ({
              value: cs.id,
              label: cs.subject?.name ?? 'Materia',
            })),
          );
        },
      });
  }

  private loadTeacherAssignments(courseSubjectId: string): void {
    this.enrollment
      .listTeacherAssignments({ course_subject_id: courseSubjectId, page: 1, page_size: 20 })
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (page) => {
          this.teacherAssignmentOptions.set(
            page.items.map((ta) => ({
              value: ta.id,
              label: ta.employee
                ? `${ta.employee.employee_code ?? '—'} · ${ta.role}`
                : 'Asignación',
            })),
          );
        },
      });
  }
}
