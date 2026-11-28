import {
  Component,
  DestroyRef,
  computed,
  inject,
  input,
  output,
  signal,
} from '@angular/core';
import { FormsModule } from '@angular/forms';
import { takeUntilDestroyed } from '@angular/core/rxjs-interop';

import { getApiErrorMessage } from '@core/errors/api-error';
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
import { courseSectionBadge } from '../utils/enrollment-presentation';
import { isNextLevel, isSameLevel, LevelRef } from '../utils/expected-level';

// =============================================================================
// PromoteBatchDialogComponent (ADR-0025)
// =============================================================================
// Revisión preseleccionada de una cohorte. Según el curso destino:
//   * nivel siguiente → se preseleccionan solo `promoted`;
//   * mismo nivel    → se preseleccionan solo `repeating`.
// Los egresados, bajas y quienes ya tienen matrícula viva en el año destino no
// se pueden marcar. El cupo del destino se valida en vivo antes de enviar.
// =============================================================================

@Component({
  selector: 'stl-promote-batch-dialog',
  imports: [FormsModule, FormDialogComponent, SelectComponent],
  templateUrl: './promote-batch-dialog.component.html',
  styleUrl: './promote-batch-dialog.component.scss',
})
export class PromoteBatchDialogComponent {
  private readonly enrollment = inject(EnrollmentService);
  private readonly destroyRef = inject(DestroyRef);

  readonly open = input(false);
  readonly sourceCourse = input<CourseResponse | null>(null);
  readonly targetCourses = input<readonly CourseResponse[]>([]);
  readonly sourceEnrollments = input<readonly EnrollmentResponse[]>([]);
  /** Todas las matrículas vivas conocidas, para detectar duplicados en el año destino. */
  readonly allEnrollments = input<readonly EnrollmentResponse[]>([]);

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

  protected readonly targetOptions = computed<SelectOption[]>(() =>
    this.targetCourses().map((course) => ({
      value: course.id,
      label: `${courseSectionBadge(course.academic_level?.name, course.section)} · ${course.enrolled_count ?? 0}/${course.max_capacity}`,
    })),
  );

  protected readonly targetCourse = computed(
    () => this.targetCourses().find((course) => course.id === this.targetId()) ?? null,
  );

  /** Estudiantes con matrícula viva en el año del curso destino elegido. */
  protected readonly enrolledStudentIds = computed<ReadonlySet<string>>(() => {
    const target = this.targetCourse();
    if (!target) return new Set<string>();
    return new Set(
      this.allEnrollments()
        .filter(
          (item) =>
            item.school_year_id === target.school_year_id &&
            ['active', 'promoted', 'repeating', 'graduated'].includes(String(item.status)),
        )
        .map((item) => item.student_id),
    );
  });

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

  /** Preselección inteligente; los ya matriculados nunca se marcan. */
  protected readonly defaultSelection = computed<ReadonlySet<string>>(() => {
    const mode = this.selectionMode();
    const wanted = mode === 'same' ? 'repeating' : mode === 'next' ? 'promoted' : null;
    return new Set(
      this.promotable()
        .filter(
          (item) =>
            !this.enrolledStudentIds().has(item.student_id) &&
            (wanted === null || item.status === wanted),
        )
        .map((item) => item.id),
    );
  });

  protected readonly availableSlots = computed(() => {
    const target = this.targetCourse();
    if (!target) return 0;
    return Math.max(0, target.max_capacity - (target.enrolled_count ?? 0));
  });

  protected readonly selectionCount = computed(() => this.selectedIds().size);
  protected readonly capacityExceeded = computed(
    () => this.selectionCount() > this.availableSlots(),
  );
  protected readonly canSubmit = computed(
    () =>
      this.summary() === null &&
      this.targetCourse() !== null &&
      this.selectionCount() > 0 &&
      !this.capacityExceeded() &&
      !this.submitting(),
  );

  protected onTargetChange(value: string): void {
    this.targetId.set(value);
    this.selectedIds.set(this.defaultSelection());
    this.summary.set(null);
    this.error.set(null);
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
    return name || student?.student_code || 'Estudiante';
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
