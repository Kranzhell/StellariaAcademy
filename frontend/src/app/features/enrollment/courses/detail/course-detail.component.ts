import { Component, DestroyRef, effect, inject, input, signal } from '@angular/core';
import { RouterLink } from '@angular/router';
import {
  FormControl,
  FormGroup,
  ReactiveFormsModule,
  Validators,
} from '@angular/forms';
import { takeUntilDestroyed } from '@angular/core/rxjs-interop';

import { EnrollmentService } from '@features/enrollment/enrollment.service';
import {
  CourseResponse,
  CreateCourseSubjectInput,
  GradingScale,
  Page,
  SubjectResponse,
} from '@features/enrollment/enrollment.types';
import { formatDateTime } from '@features/enrollment/utils/enrollment-presentation';
import { SelectComponent, SelectOption } from '@shared/select/select.component';
import { TextInputComponent } from '@shared/text-input/text-input.component';
import { FormDialogComponent } from '@shared/form-dialog/form-dialog.component';

const GRADING_SCALE_OPTIONS: ReadonlyArray<SelectOption> = [
  { value: 'quantitative_1_20', label: 'Cuantitativa 1–20' },
  { value: 'qualitative_letters_a_e', label: 'Cualitativa A–E' },
  { value: 'qualitative_descriptive_ebra', label: 'Cualitativa E/B/R/A' },
];

@Component({
  selector: 'stl-course-detail',
  imports: [
    RouterLink,
    ReactiveFormsModule,
    TextInputComponent,
    SelectComponent,
    FormDialogComponent,
  ],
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

  // ── Estado del modal agregar materia ─────────────────────────

  protected readonly addOpen = signal(false);
  protected readonly addSubmitting = signal(false);
  protected readonly addError = signal<string | null>(null);
  protected readonly addFormId = 'add-course-subject-form';
  protected readonly gradingScaleOptions = GRADING_SCALE_OPTIONS;
  protected readonly subjectOptions = signal<SelectOption[]>([]);

  protected readonly addForm = new FormGroup({
    subject_id: new FormControl('', { nonNullable: true, validators: [Validators.required] }),
    grading_scale: new FormControl<GradingScale>('quantitative_1_20', { nonNullable: true }),
    weekly_hours: new FormControl(0, { nonNullable: true, validators: [Validators.min(0)] }),
  });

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

  protected openAddSubjectDialog(): void {
    this.addError.set(null);
    this.addForm.reset({
      subject_id: '',
      grading_scale: 'quantitative_1_20',
      weekly_hours: 0,
    });
    this.loadSubjectOptions();
    this.addOpen.set(true);
  }

  protected closeAddSubjectDialog(): void {
    this.addOpen.set(false);
  }

  protected submitAddSubject(): void {
    const course = this.course();
    if (!course || this.addForm.invalid) {
      this.addForm.markAllAsTouched();
      return;
    }
    this.addSubmitting.set(true);
    this.addError.set(null);
    const raw = this.addForm.getRawValue();
    const input: CreateCourseSubjectInput = {
      subject_id: raw.subject_id,
      grading_scale: raw.grading_scale,
      weekly_hours: raw.weekly_hours,
    };
    this.enrollment
      .createCourseSubject(course.id, input)
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: () => {
          this.addSubmitting.set(false);
          this.addOpen.set(false);
          this.loadCourseSubjects(course.id);
        },
        error: () => {
          this.addSubmitting.set(false);
          this.addError.set('No se pudo agregar la materia al curso.');
        },
      });
  }

  private loadSubjectOptions(): void {
    this.enrollment
      .listSubjects({ limit: 100 })
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (page: Page<SubjectResponse>) => {
          this.subjectOptions.set(
            page.items.map((s) => ({
              value: s.id,
              label: s.code ? `${s.code} · ${s.name}` : s.name,
            })),
          );
        },
      });
  }
}
