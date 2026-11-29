import {
  Component,
  DestroyRef,
  OnChanges,
  SimpleChanges,
  computed,
  inject,
  input,
  output,
  signal,
} from '@angular/core';
import { FormsModule } from '@angular/forms';
import { takeUntilDestroyed } from '@angular/core/rxjs-interop';
import { forkJoin, of } from 'rxjs';

import { getApiErrorMessage } from '@core/errors/api-error';
import { Permission } from '@core/auth/permissions';
import { SessionService } from '@core/session/session.service';
import { fetchAllPages } from '@core/utils/fetch-all-pages.util';
import {
  AcademicCalendarService,
} from '@features/academic-calendar/academic-calendar.service';
import {
  PromoteYearPreviewResponse,
  PromoteYearProposal,
  PromoteYearResponse,
  SchoolYearResponse,
  schoolYearOptionLabel,
} from '@features/academic-calendar/academic-calendar.types';
import { FormDialogComponent } from '@shared/form-dialog/form-dialog.component';
import { SelectComponent, SelectOption } from '@shared/select/select.component';
import { EnrollmentService } from '../enrollment.service';
import { CourseResponse } from '../enrollment.types';
import {
  courseOptionLabel,
  courseSelectInput,
  courseSelectOptions,
} from '../utils/course-select-options';

interface PromoteYearGroup {
  readonly courseId: string;
  readonly label: string;
  readonly origins: string[];
  readonly students: readonly PromoteYearProposal[];
  readonly incoming: number;
  readonly active: number;
  readonly capacity: number;
  readonly free: number;
  readonly deficit: number;
  readonly proposed: number;
}

const STATUS_LABEL: Readonly<Record<string, string>> = {
  active: 'Activa',
  promoted: 'Promovida',
  repeating: 'Repite',
  graduated: 'Graduada',
  withdrawn: 'Retirada',
  transferred: 'Trasladada',
  cancelled: 'Cancelada',
};

const REASON_LABEL: Readonly<Record<string, string>> = {
  ineligible_status: 'Estado no promocionable (egresada, retirada, trasladada o cancelada)',
  already_enrolled: 'Ya tiene matrícula viva en el año destino',
  not_promotable_level: 'Nivel sin promoción: egreso o dato cerrado por revisar',
  no_target_course: 'No hay curso de su nivel en el año destino',
};

const MAPPING_LABEL: Readonly<Record<string, string>> = {
  same_section: 'Misma sección',
  unique_section: 'Sección única',
  balanced: 'Reparto equilibrado',
  override: 'Ajuste manual',
};

// =============================================================================
// PromoteYearDialogComponent (ADR-0027)
// =============================================================================
// Paso 2 del flujo de fin de año: una vez clonada la estructura, mueve a todo
// el plantel al año nuevo. La tabla se agrupa por curso destino y permite
// revisar el reparto de los niveles partidos en A/B antes de confirmar.
// =============================================================================

@Component({
  selector: 'stl-promote-year-dialog',
  imports: [FormsModule, FormDialogComponent, SelectComponent],
  templateUrl: './promote-year-dialog.component.html',
  styleUrl: './promote-year-dialog.component.scss',
})
export class PromoteYearDialogComponent implements OnChanges {
  readonly open = input(false);
  readonly targetSchoolYear = input<SchoolYearResponse | null>(null);

  readonly openChange = output<boolean>();
  readonly promoted = output<PromoteYearResponse>();

  private readonly calendar = inject(AcademicCalendarService);
  private readonly enrollment = inject(EnrollmentService);
  private readonly session = inject(SessionService);
  private readonly destroyRef = inject(DestroyRef);

  protected readonly formId = 'promote-year-form';
  protected readonly sourceId = signal('');
  protected readonly sourceOptions = signal<SelectOption[]>([]);
  protected readonly preview = signal<PromoteYearPreviewResponse | null>(null);
  protected readonly courses = signal<readonly CourseResponse[]>([]);
  protected readonly overrides = signal<Readonly<Record<string, string>>>({});
  protected readonly autoExpand = signal(false);
  protected readonly loading = signal(false);
  protected readonly submitting = signal(false);
  protected readonly error = signal<string | null>(null);
  protected readonly summary = signal<PromoteYearResponse | null>(null);

  protected readonly statusLabel = STATUS_LABEL;
  protected readonly reasonLabel = REASON_LABEL;
  protected readonly mappingLabel = MAPPING_LABEL;

  protected readonly canManageCapacity = computed(() =>
    this.session.can(Permission.CourseManage),
  );

  private readonly courseById = computed(
    () => new Map(this.courses().map((course) => [course.id, course])),
  );

  protected readonly targetOptions = computed<SelectOption[]>(() =>
    courseSelectOptions(this.courses().map(courseSelectInput)),
  );

  protected readonly effectivePlans = computed(() => {
    const plans = this.preview()?.planned ?? [];
    const overrides = this.overrides();
    return plans.map((plan) => ({
      ...plan,
      target_course_id: overrides[plan.enrollment_id] ?? plan.target_course_id,
    }));
  });

  protected readonly groups = computed<PromoteYearGroup[]>(() => {
    const preview = this.preview();
    if (!preview) return [];
    const courseById = this.courseById();
    const capacityByCourse = new Map(
      preview.courses.map((course) => [course.course_id, course]),
    );
    const buckets = new Map<string, PromoteYearProposal[]>();
    for (const plan of this.effectivePlans()) {
      const students = buckets.get(plan.target_course_id) ?? [];
      students.push(plan);
      buckets.set(plan.target_course_id, students);
    }

    return [...buckets.entries()]
      .map(([courseId, students]) => {
        const course = courseById.get(courseId);
        const baseline = capacityByCourse.get(courseId);
        const capacity = course?.max_capacity ?? baseline?.max_capacity ?? 0;
        const active = baseline?.current_active ?? course?.enrolled_count ?? 0;
        const free = Math.max(0, capacity - active);
        const incoming = students.length;
        const deficit = Math.max(0, incoming - free);
        const origins = [
          ...new Set(
            students.map((student) => this.courseLabelFor(student.source_course_id)),
          ),
        ];
        return {
          courseId,
          label: this.courseLabelFor(courseId),
          origins,
          students,
          incoming,
          active,
          capacity,
          free,
          deficit,
          proposed: capacity + deficit,
        };
      })
      .sort((a, b) => a.label.localeCompare(b.label, 'es'));
  });

  protected readonly capacityConflicts = computed(() =>
    this.groups().reduce((total, group) => total + group.deficit, 0),
  );

  protected readonly canSubmit = computed(
    () =>
      this.summary() === null &&
      this.preview() !== null &&
      this.preview()!.planned_count > 0 &&
      this.sourceId() !== '' &&
      !this.submitting() &&
      !this.loading() &&
      (this.capacityConflicts() === 0 ||
        (this.autoExpand() && this.canManageCapacity())),
  );

  protected readonly capacityNotice = computed(() => {
    const deficit = this.capacityConflicts();
    if (deficit === 0) return null;
    if (this.canManageCapacity()) {
      return `Faltan ${deficit} cupos en los cursos destino. Marca «Ampliar automáticamente la capacidad» para completar el lote.`;
    }
    return `Faltan ${deficit} cupos y no tienes permiso para ampliarlos. Reparte los estudiantes en otras secciones o pide a Dirección que amplíe el cupo.`;
  });

  protected readonly omittedCount = computed(() => {
    const summary = this.summary();
    if (!summary) return 0;
    return (
      summary.skipped_ineligible +
      summary.skipped_already_enrolled +
      summary.skipped_unresolved
    );
  });

  ngOnChanges(changes: SimpleChanges): void {
    if (changes['open']?.currentValue === true) {
      this.reset();
      this.loading.set(true);
      const targetYearId = this.targetSchoolYear()?.id;
      forkJoin({
        years: fetchAllPages((page) => this.calendar.listSchoolYears({ page })),
        // Solo los cursos del año destino: el selector de mappings no necesita
        // el histórico completo de los diez años escolares.
        courses: targetYearId
          ? fetchAllPages((page) =>
              this.enrollment.listCourses({
                school_year_id: targetYearId,
                page,
                page_size: 100,
              }),
            )
          : of([] as CourseResponse[]),
      })
        .pipe(takeUntilDestroyed(this.destroyRef))
        .subscribe({
          next: ({ years, courses }) => {
            this.courses.set(courses);
            const targetId = this.targetSchoolYear()?.id;
            const closed = years.filter(
              (year) => year.status === 'closed' && year.id !== targetId,
            );
            this.sourceOptions.set(
              closed.map((year) => ({
                value: year.id,
                label: schoolYearOptionLabel(year),
              })),
            );
            this.loading.set(false);
            if (closed.length > 0) {
              this.sourceId.set(closed[0].id);
              this.loadPreview();
            } else {
              this.error.set('No hay años escolares cerrados para promover.');
            }
          },
          error: (err: unknown) => {
            this.loading.set(false);
            this.error.set(
              getApiErrorMessage(err, 'No se pudieron cargar los años y cursos.'),
            );
          },
        });
    }
  }

  protected courseLabelFor(courseId: string): string {
    const course = this.courseById().get(courseId);
    return course ? courseOptionLabel(courseSelectInput(course)) : courseId;
  }

  protected onSourceChange(value: string): void {
    this.sourceId.set(value);
    this.preview.set(null);
    this.overrides.set({});
    this.summary.set(null);
    this.error.set(null);
    if (value) this.loadPreview();
  }

  protected changeTarget(enrollmentId: string, courseId: string): void {
    this.overrides.update((current) => ({ ...current, [enrollmentId]: courseId }));
  }

  protected hasOverride(enrollmentId: string): boolean {
    return Boolean(this.overrides()[enrollmentId]);
  }

  private loadPreview(): void {
    const targetId = this.targetSchoolYear()?.id;
    const sourceId = this.sourceId();
    if (!targetId || !sourceId) return;
    this.loading.set(true);
    this.error.set(null);
    this.calendar
      .getPromoteYearPreview(targetId, { source_school_year_id: sourceId })
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (preview) => {
          this.preview.set(preview);
          this.loading.set(false);
        },
        error: (err: unknown) => {
          this.loading.set(false);
          this.error.set(
            getApiErrorMessage(err, 'No se pudo preparar la promoción del año.'),
          );
        },
      });
  }

  protected submit(): void {
    const targetId = this.targetSchoolYear()?.id;
    if (!targetId || !this.canSubmit()) return;
    const overrides = Object.entries(this.overrides()).map(
      ([enrollment_id, target_course_id]) => ({ enrollment_id, target_course_id }),
    );
    this.submitting.set(true);
    this.error.set(null);
    this.calendar
      .promoteYear(targetId, {
        source_school_year_id: this.sourceId(),
        auto_expand_capacity: this.autoExpand() && this.canManageCapacity(),
        mapping_overrides: overrides,
      })
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (result) => {
          this.submitting.set(false);
          this.summary.set(result);
          this.promoted.emit(result);
        },
        error: (err: unknown) => {
          this.submitting.set(false);
          this.error.set(
            getApiErrorMessage(err, 'No se pudo promover el año escolar.'),
          );
        },
      });
  }

  protected close(): void {
    if (this.submitting()) return;
    this.openChange.emit(false);
  }

  protected onOpenChange(open: boolean): void {
    if (!open) this.close();
  }

  private reset(): void {
    this.sourceId.set('');
    this.sourceOptions.set([]);
    this.preview.set(null);
    this.overrides.set({});
    this.autoExpand.set(false);
    this.summary.set(null);
    this.error.set(null);
  }
}
