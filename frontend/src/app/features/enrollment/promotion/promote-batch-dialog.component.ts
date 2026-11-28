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

import { getApiErrorMessage } from '@core/errors/api-error';
import { Permission } from '@core/auth/permissions';
import { SessionService } from '@core/session/session.service';
import { FormDialogComponent } from '@shared/form-dialog/form-dialog.component';
import { SelectComponent, SelectOption } from '@shared/select/select.component';
import { EnrollmentService } from '../enrollment.service';
import {
  CourseResponse,
  EnrollmentResponse,
  ENROLLMENT_STATUS_LABEL,
  ENROLLMENT_STATUS_TONE,
  PromoteBatchResponse,
} from '../enrollment.types';
import { courseSectionText } from '../utils/enrollment-presentation';
import { isNextLevel, isSameLevel, LevelRef, nextLevel } from '../utils/expected-level';

// =============================================================================
// PromoteBatchDialogComponent (ADR-0025)
// =============================================================================
// Al abrir se busca el curso destino natural del nivel siguiente (misma letra
// de sección, o «Única») y se marcan quienes pueden avanzar. El cupo se calcula
// en vivo: si no caben todos se puede repartir entre secciones del mismo
// nivel o, con permiso de Dirección/Coordinación, ampliar el cupo aquí mismo.
// =============================================================================

@Component({
  selector: 'stl-promote-batch-dialog',
  imports: [FormsModule, FormDialogComponent, SelectComponent],
  templateUrl: './promote-batch-dialog.component.html',
  styleUrl: './promote-batch-dialog.component.scss',
})
export class PromoteBatchDialogComponent implements OnChanges {
  private readonly enrollment = inject(EnrollmentService);
  private readonly session = inject(SessionService);
  private readonly destroyRef = inject(DestroyRef);

  readonly open = input(false);
  readonly sourceCourse = input<CourseResponse | null>(null);
  readonly targetCourses = input<readonly CourseResponse[]>([]);
  readonly sourceEnrollments = input<readonly EnrollmentResponse[]>([]);
  /** Todas las matrículas vivas conocidas, para detectar duplicados en el año destino. */
  readonly allEnrollments = input<readonly EnrollmentResponse[]>([]);
  /** El curso origen pertenece a un año cerrado (ADR-0025). */
  readonly sourceYearClosed = input(false);

  readonly openChange = output<boolean>();
  readonly promoted = output<PromoteBatchResponse>();

  protected readonly formId = 'promote-batch-form';
  protected readonly targetId = signal('');
  protected readonly selectedIds = signal<ReadonlySet<string>>(new Set<string>());
  protected readonly submitting = signal(false);
  protected readonly error = signal<string | null>(null);
  protected readonly summary = signal<PromoteBatchResponse | null>(null);
  protected readonly statusLabel = ENROLLMENT_STATUS_LABEL;
  protected readonly statusTone = ENROLLMENT_STATUS_TONE;
  /** Cupos ya ampliados en esta sesión del modal, sin cerrarlo. */
  private readonly capacityOverrides = signal<Readonly<Record<string, number>>>({});
  protected readonly expandingCapacity = signal(false);

  protected readonly canManageCapacity = computed(() =>
    this.session.can(Permission.CourseManage),
  );

  protected readonly targetOptions = computed<SelectOption[]>(() =>
    this.targetCourses().map((course) => ({
      value: course.id,
      label: `${this.courseName(course)} · ${this.slotsFor(course)} cupos libres`,
    })),
  );

  protected readonly targetCourse = computed(
    () => this.targetCourses().find((course) => course.id === this.targetId()) ?? null,
  );

  /** Destino natural: nivel siguiente, misma sección (o Única) y con cupo. */
  protected readonly naturalTarget = computed<CourseResponse | null>(() => {
    const source = this.sourceCourse();
    if (!source) return null;
    const level = this.levelOf(source);
    if (!level) return null;
    const next = nextLevel(level);
    if (!next) return null;
    const candidates = this.targetCourses().filter(
      (course) => course.academic_level.stage === next.stage
        && course.academic_level.level_number === next.level_number,
    );
    if (candidates.length === 0) return null;

    const section = source.section.trim().toUpperCase();
    const byPreference = (course: CourseResponse): number => {
      const candidate = course.section.trim().toUpperCase();
      if (candidate === section) return 0;
      if (candidate === 'U') return 1;
      return 2;
    };
    const ordered = [...candidates].sort(
      (a, b) => byPreference(a) - byPreference(b) || a.section.localeCompare(b.section),
    );
    const eligibleCount = this.promotable().filter(
      (item) => !this.enrolledIdsFor(ordered[0]).has(item.student_id),
    ).length;
    return ordered.find((course) => this.slotsFor(course) >= eligibleCount) ?? ordered[0] ?? null;
  });

  /** Matrículas vivas en el año del curso indicado. */
  private enrolledIdsFor(course: CourseResponse | null): ReadonlySet<string> {
    if (!course) return new Set<string>();
    return new Set(
      this.allEnrollments()
        .filter(
          (item) =>
            item.school_year_id === course.school_year_id &&
            ['active', 'promoted', 'repeating', 'graduated'].includes(String(item.status)),
        )
        .map((item) => item.student_id),
    );
  }

  protected readonly enrolledStudentIds = computed(() =>
    this.enrolledIdsFor(this.targetCourse()),
  );

  protected readonly promotable = computed(() =>
    this.sourceEnrollments().filter(
      (item) => item.status === 'promoted' || item.status === 'repeating',
    ),
  );

  protected readonly excludedCount = computed(
    () => this.sourceEnrollments().length - this.promotable().length,
  );

  protected readonly levelOf = (course: CourseResponse | null): LevelRef | null =>
    course
      ? {
          stage: course.academic_level.stage,
          level_number: course.academic_level.level_number,
        }
      : null;

  protected readonly selectionMode = computed<'next' | 'same' | 'custom'>(() => {
    const source = this.levelOf(this.sourceCourse());
    const target = this.levelOf(this.targetCourse());
    if (!source || !target) return 'custom';
    if (isSameLevel(source, target)) return 'same';
    if (isNextLevel(source, target)) return 'next';
    return 'custom';
  });

  private isWantedStatus(item: EnrollmentResponse, mode: 'next' | 'same' | 'custom'): boolean {
    const wanted = mode === 'same' ? 'repeating' : mode === 'next' ? 'promoted' : null;
    return wanted === null || item.status === wanted;
  }

  /** Preselección inteligente para un destino concreto; nunca marca duplicados. */
  private defaultSelectionFor(target: CourseResponse | null): ReadonlySet<string> {
    const mode = target
      ? this.modeFor(this.levelOf(this.sourceCourse()), this.levelOf(target))
      : 'custom';
    const enrolled = this.enrolledIdsFor(target);
    return new Set(
      this.promotable()
        .filter(
          (item) =>
            !enrolled.has(item.student_id) && this.isWantedStatus(item, mode),
        )
        .map((item) => item.id),
    );
  }

  private modeFor(source: LevelRef | null, target: LevelRef | null): 'next' | 'same' | 'custom' {
    if (!source || !target) return 'custom';
    if (isSameLevel(source, target)) return 'same';
    if (isNextLevel(source, target)) return 'next';
    return 'custom';
  }

  protected readonly defaultSelection = computed(() =>
    this.defaultSelectionFor(this.targetCourse()),
  );

  private slotsFor(course: CourseResponse): number {
    const capacity = this.capacityOverrides()[course.id] ?? course.max_capacity;
    return Math.max(0, capacity - (course.enrolled_count ?? 0));
  }

  protected readonly availableSlots = computed(() => {
    const target = this.targetCourse();
    return target ? this.slotsFor(target) : 0;
  });

  protected readonly selectionCount = computed(() => this.selectedIds().size);
  protected readonly capacityExceeded = computed(
    () => this.selectionCount() > this.availableSlots(),
  );
  protected readonly excessCount = computed(() =>
    Math.max(0, this.selectionCount() - this.availableSlots()),
  );
  protected readonly allEligibleSelected = computed(
    () => this.selectionCount() === this.defaultSelection().size && this.selectionCount() > 0,
  );
  protected readonly fitsAll = computed(
    () => this.allEligibleSelected() && !this.capacityExceeded(),
  );
  protected readonly increasedCapacity = computed(() => {
    const target = this.targetCourse();
    return target
      ? (this.capacityOverrides()[target.id] ?? target.max_capacity) + this.excessCount()
      : 0;
  });

  protected readonly canSubmit = computed(
    () =>
      this.summary() === null &&
      this.targetCourse() !== null &&
      this.selectionCount() > 0 &&
      !this.capacityExceeded() &&
      !this.submitting(),
  );

  protected readonly routeHeader = computed(() => {
    const source = this.sourceCourse();
    const target = this.targetCourse();
    if (!source || !target) return '';
    const origin = this.sourceYearClosed() ? 'año cerrado' : 'año origen';
    return `De: ${this.courseName(source)} (${origin} · ${source.school_year?.name ?? '—'}) → A: ${this.courseName(target)} (${target.school_year?.name ?? '—'})`;
  });

  ngOnChanges(changes: SimpleChanges): void {
    if (changes['open']?.currentValue === true) {
      this.capacityOverrides.set({});
      this.summary.set(null);
      this.error.set(null);
      const natural = this.naturalTarget();
      this.targetId.set(natural?.id ?? '');
      this.selectedIds.set(this.defaultSelectionFor(natural));
    }
  }

  protected courseName(course: CourseResponse | null): string {
    if (!course) return '—';
    return courseSectionText(course.academic_level?.name, course.section);
  }

  protected onTargetChange(value: string): void {
    const previous = this.targetCourse();
    const next = this.targetCourses().find((course) => course.id === value) ?? null;
    this.targetId.set(value);
    this.summary.set(null);
    this.error.set(null);
    if (!previous || !next || previous.academic_level_id !== next.academic_level_id) {
      // Cambio de nivel: recalcula la preselección (promovidos vs. repitientes).
      this.selectedIds.set(this.defaultSelectionFor(next));
      return;
    }
    // Misma letra de sección u otra sección del mismo nivel: se conserva la
    // selección para poder repartir el lote entre secciones.
    const enrolled = this.enrolledIdsFor(next);
    this.selectedIds.update((current) => {
      const kept = [...current].filter((id) => {
        const item = this.sourceEnrollments().find((enrollment) => enrollment.id === id);
        return item !== undefined && !enrolled.has(item.student_id);
      });
      return new Set(kept);
    });
  }

  protected isSelected(id: string): boolean {
    return this.selectedIds().has(id);
  }

  protected isAlreadyEnrolled(item: EnrollmentResponse): boolean {
    return this.enrolledStudentIds().has(item.student_id);
  }

  protected toggle(id: string, event: Event): void {
    const checked = (event.target as HTMLInputElement).checked;
    this.selectedIds.update((current) => {
      const next = new Set(current);
      if (checked) next.add(id);
      else next.delete(id);
      return next;
    });
  }

  protected selectAll(): void {
    this.selectedIds.set(this.defaultSelection());
  }

  protected clearSelection(): void {
    this.selectedIds.set(new Set<string>());
  }

  /** Marca solo los primeros que caben para repartir con otra sección. */
  protected selectUpToCapacity(): void {
    const target = this.targetCourse();
    if (!target) return;
    const enrolled = this.enrolledIdsFor(target);
    const mode = this.selectionMode();
    this.selectedIds.set(
      new Set(
        this.promotable()
          .filter(
            (item) =>
              !enrolled.has(item.student_id) && this.isWantedStatus(item, mode),
          )
          .slice(0, this.availableSlots())
          .map((item) => item.id),
      ),
    );
  }

  protected expandCapacity(): void {
    const target = this.targetCourse();
    if (!target || !this.canManageCapacity() || this.excessCount() === 0 || this.expandingCapacity()) {
      return;
    }
    this.expandingCapacity.set(true);
    this.error.set(null);
    this.enrollment
      .updateCourse(target.id, { max_capacity: this.increasedCapacity() })
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (updated) => {
          this.expandingCapacity.set(false);
          this.capacityOverrides.update((current) => ({
            ...current,
            [target.id]: updated.max_capacity,
          }));
        },
        error: (err: unknown) => {
          this.expandingCapacity.set(false);
          this.error.set(getApiErrorMessage(err, 'No se pudo ampliar el cupo de la sección.'));
        },
      });
  }

  protected statusClass(status: string): string {
    return this.statusTone[status as keyof typeof this.statusTone] ?? '';
  }

  protected statusText(status: string): string {
    return this.statusLabel[status as keyof typeof this.statusLabel] ?? status;
  }

  protected studentName(item: EnrollmentResponse): string {
    const student = item.student;
    const name = [student?.first_names, student?.last_names]
      .filter((part) => (part ?? '').trim().length > 0)
      .join(' ');
    return `${name || 'Estudiante'} (${student?.student_code || 'Sin código'})`;
  }

  protected submit(): void {
    if (this.summary()) {
      this.close();
      return;
    }
    const source = this.sourceCourse();
    const target = this.targetCourse();
    if (!source || !target || !this.canSubmit()) return;

    this.submitting.set(true);
    this.error.set(null);
    this.enrollment
      .promoteBatch({
        source_course_id: source.id,
        target_course_id: target.id,
        enrollment_ids: [...this.selectedIds()],
      })
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (summary) => {
          this.submitting.set(false);
          this.summary.set(summary);
          this.promoted.emit(summary);
        },
        error: (err) => {
          this.submitting.set(false);
          this.error.set(getApiErrorMessage(err, 'No se pudo promover la sección.'));
        },
      });
  }

  protected close(): void {
    if (this.submitting()) return;
    this.targetId.set('');
    this.selectedIds.set(new Set<string>());
    this.summary.set(null);
    this.error.set(null);
    this.openChange.emit(false);
  }

  protected onOpenChange(open: boolean): void {
    if (!open) this.close();
  }
}
