import { Component, computed, DestroyRef, effect, inject, input, signal } from '@angular/core';
import { Router, RouterLink } from '@angular/router';
import {
  FormControl,
  FormGroup,
  ReactiveFormsModule,
  Validators,
} from '@angular/forms';
import { takeUntilDestroyed } from '@angular/core/rxjs-interop';

import { getApiErrorStatus, getApiErrorCode, getApiErrorMessage } from '@core/errors/api-error';
import { Permission } from '@core/auth/permissions';
import { SessionService } from '@core/session/session.service';
import { fetchAllPages } from '@core/utils/fetch-all-pages.util';
import { AcademicCalendarService } from '@features/academic-calendar/academic-calendar.service';
import { SchedulingService } from '@features/scheduling/scheduling.service';
import {
  ClassroomResponse,
  DAY_OF_WEEK_LABEL,
  ScheduleSlotResponse,
  UpdateScheduleSlotInput,
  scheduleOverlapCopy,
} from '@features/scheduling/scheduling.types';
import {
  dayOfWeekLabel,
  formatDateTime,
  isValidTimeRange,
  slotCourseLabel,
  slotSubjectLabel,
  slotTeacherLabel,
  timeLabel,
  toApiTime,
} from '@features/scheduling/utils/scheduling-presentation';
import { ConfirmDialogComponent } from '@shared/confirm-dialog/confirm-dialog.component';
import { FormDialogComponent } from '@shared/form-dialog/form-dialog.component';
import { SelectComponent, SelectOption } from '@shared/select/select.component';
import { TextInputComponent } from '@shared/text-input/text-input.component';
import { ToastService } from '@shared/toast/toast.service';
import { IconComponent } from '@shared/icon/icon.component';

const DAY_OF_WEEK_OPTIONS: ReadonlyArray<SelectOption> = [
  { value: '1', label: DAY_OF_WEEK_LABEL[1] },
  { value: '2', label: DAY_OF_WEEK_LABEL[2] },
  { value: '3', label: DAY_OF_WEEK_LABEL[3] },
  { value: '4', label: DAY_OF_WEEK_LABEL[4] },
  { value: '5', label: DAY_OF_WEEK_LABEL[5] },
  { value: '6', label: DAY_OF_WEEK_LABEL[6] },
  { value: '7', label: DAY_OF_WEEK_LABEL[7] },
];

@Component({
  selector: 'stl-schedule-slot-detail',
  imports: [
    RouterLink,
    ReactiveFormsModule,
    TextInputComponent,
    SelectComponent,
    FormDialogComponent,
    ConfirmDialogComponent,
    IconComponent,
  ],
  templateUrl: './schedule-slot-detail.component.html',
  styleUrl: './schedule-slot-detail.component.scss',
})
export class ScheduleSlotDetailComponent {
  protected readonly id = input('');

  private readonly scheduling = inject(SchedulingService);
  private readonly academicCalendar = inject(AcademicCalendarService);
  private readonly router = inject(Router);
  private readonly destroyRef = inject(DestroyRef);
  private readonly session = inject(SessionService);

  protected readonly canManage = computed(() => this.session.can(Permission.ScheduleManage));
  private readonly toast = inject(ToastService);

  protected readonly slot = signal<ScheduleSlotResponse | null>(null);
  protected readonly loading = signal(false);
  protected readonly loadError = signal<string | null>(null);
  protected readonly notFound = signal(false);

  // ── Estado del modal editar ────────────────────────────
  protected readonly editOpen = signal(false);
  protected readonly editSubmitting = signal(false);
  protected readonly editError = signal<string | null>(null);
  protected readonly editTimeError = signal<string | null>(null);
  protected readonly editFormId = 'edit-schedule-slot-form';
  protected readonly dayOfWeekOptions = DAY_OF_WEEK_OPTIONS;
  protected readonly termOptions = signal<SelectOption[]>([]);
  protected readonly classroomOptions = signal<SelectOption[]>([]);

  protected readonly editForm = new FormGroup({
    term_id: new FormControl(''),
    classroom_id: new FormControl(''),
    day_of_week: new FormControl<string>('1', { nonNullable: true, validators: [Validators.required] }),
    starts_at: new FormControl('', { nonNullable: true, validators: [Validators.required] }),
    ends_at: new FormControl('', { nonNullable: true, validators: [Validators.required] }),
  });

  // ── Estado del modal eliminar ──────────────────────────
  protected readonly deleteOpen = signal(false);
  protected readonly deleteSubmitting = signal(false);
  protected readonly deleteError = signal<string | null>(null);

  constructor() {
    effect(() => {
      const id = this.id();
      if (id && this.slot()?.id !== id) {
        this.load(id);
      }
    });
  }

  protected dayLabel(): string {
    const s = this.slot();
    return s ? dayOfWeekLabel(s.day_of_week) : '—';
  }

  protected startsAtLabel(): string {
    return timeLabel(this.slot()?.starts_at ?? null);
  }

  protected endsAtLabel(): string {
    return timeLabel(this.slot()?.ends_at ?? null);
  }

  protected termLabel(): string {
    const t = this.slot()?.term;
    if (!t) return 'Sin lapso específico';
    return t.name ? `Lapso ${t.term_number} · ${t.name}` : `Lapso ${t.term_number}`;
  }

  protected schoolYearLabel(): string {
    const sy = this.slot()?.school_year;
    return sy ? `${sy.code} · ${sy.name}` : '—';
  }

  protected sectionLabel(): string {
    return this.slot()?.course?.section ?? '—';
  }

  protected courseLabel(): string {
    const slot = this.slot();
    return slot ? slotCourseLabel(slot) : '—';
  }

  protected subjectLabel(): string {
    const slot = this.slot();
    return slot ? slotSubjectLabel(slot) : '—';
  }

  protected teacherLabel(): string {
    const slot = this.slot();
    return slot ? slotTeacherLabel(slot) : '—';
  }

  protected teacherRoleLabel(): string {
    const role = this.slot()?.teacher_assignment?.role;
    return (
      { primary: 'Principal', co_teacher: 'Co-docente', assistant: 'Asistente', substitute: 'Suplente' } as Record<string, string>
    )[role ?? ''] ?? (role ?? '—');
  }

  protected classroomLabel(): string {
    const c = this.slot()?.classroom;
    if (!c) return 'Sin aula';
    return c.name ? `${c.code} · ${c.name}` : c.code;
  }

  protected createdAtLabel(): string {
    const s = this.slot();
    return s ? formatDateTime(s.created_at) : '—';
  }

  protected updatedAtLabel(): string {
    const s = this.slot();
    return s ? formatDateTime(s.updated_at) : '—';
  }

  // ── Editar ─────────────────────────────────────────────

  protected openEditDialog(): void {
    const s = this.slot();
    if (!s) return;
    this.editError.set(null);
    this.editTimeError.set(null);
    this.editForm.reset({
      term_id: s.term_id ?? '',
      classroom_id: s.classroom_id ?? '',
      day_of_week: String(s.day_of_week),
      starts_at: timeLabel(s.starts_at),
      ends_at: timeLabel(s.ends_at),
    });
    this.loadEditDependencies(s.school_year_id);
    this.editOpen.set(true);
  }

  protected closeEditDialog(): void {
    this.editOpen.set(false);
  }

  protected submitEdit(): void {
    if (this.editForm.invalid) {
      this.editForm.markAllAsTouched();
      return;
    }
    const raw = this.editForm.getRawValue();
    if (!isValidTimeRange(raw.starts_at, raw.ends_at)) {
      this.editTimeError.set('La hora de fin debe ser posterior a la hora de inicio.');
      return;
    }
    this.editTimeError.set(null);
    const id = this.slot()?.id;
    if (!id) return;
    this.editSubmitting.set(true);
    this.editError.set(null);
    const input: UpdateScheduleSlotInput = {
      term_id: raw.term_id || null,
      classroom_id: raw.classroom_id || null,
      day_of_week: Number(raw.day_of_week),
      starts_at: toApiTime(raw.starts_at),
      ends_at: toApiTime(raw.ends_at),
    };
    this.scheduling
      .updateScheduleSlot(id, input)
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (updated) => {
          this.slot.set(updated);
          this.editSubmitting.set(false);
          this.editOpen.set(false);
        },
        error: (err) => {
          this.editSubmitting.set(false);
          const code = getApiErrorCode(err);
          const msg = code
            ? scheduleOverlapCopy(code)
            : getApiErrorMessage(err, 'No se pudo actualizar el bloque horario.');
          this.editError.set(msg);
        },
      });
  }

  // ── Eliminar ───────────────────────────────────────────

  protected openDeleteDialog(): void {
    this.deleteOpen.set(true);
  }

  protected closeDeleteDialog(): void {
    this.deleteOpen.set(false);
  }

  protected confirmDelete(): void {
    const id = this.slot()?.id;
    if (!id) return;
    this.deleteSubmitting.set(true);
    this.deleteError.set(null);
    this.scheduling
      .deleteScheduleSlot(id)
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: () => {
          this.deleteSubmitting.set(false);
          this.deleteOpen.set(false);
          this.toast.success('Bloque horario eliminado.');
          this.router.navigate(['/scheduling/schedule-slots']);
        },
        error: (err) => {
          this.deleteSubmitting.set(false);
          const code = getApiErrorCode(err);
          this.deleteError.set(
            code
              ? scheduleOverlapCopy(code)
              : getApiErrorMessage(err, 'No se pudo eliminar el bloque horario.'),
          );
        },
      });
  }

  private loadEditDependencies(schoolYearId: string): void {
    if (schoolYearId) {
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
    fetchAllPages<ClassroomResponse>(
      (page) => this.scheduling.listClassrooms({ page, page_size: 25 }),
    )
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (classrooms) => {
          this.classroomOptions.set(
            classrooms.map((cl) => ({ value: cl.id, label: cl.code })),
          );
        },
      });
  }

  private load(id: string): void {
    this.loading.set(true);
    this.loadError.set(null);
    this.notFound.set(false);
    this.scheduling
      .getScheduleSlot(id)
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (s) => {
          this.slot.set(s);
          this.loading.set(false);
        },
        error: (err) => {
          if (getApiErrorStatus(err) === 404) {
            this.notFound.set(true);
          } else {
            this.loadError.set(getApiErrorMessage(err, 'No se pudo cargar el bloque horario.'));
          }
          this.loading.set(false);
        },
      });
  }
  protected retryLoad(): void {
    this.loadError.set(null);
    this.notFound.set(false);
    this.load(this.id());
  }

}
