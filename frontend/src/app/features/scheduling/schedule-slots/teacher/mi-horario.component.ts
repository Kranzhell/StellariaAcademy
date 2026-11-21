import { NgTemplateOutlet } from '@angular/common';
import { Component, DestroyRef, OnInit, computed, inject, signal } from '@angular/core';
import { takeUntilDestroyed } from '@angular/core/rxjs-interop';
import { Router } from '@angular/router';
import { forkJoin, take } from 'rxjs';

import { getApiErrorMessage, getApiErrorStatus } from '@core/errors/api-error';
import { fetchAllPages } from '@core/utils/fetch-all-pages.util';
import { AcademicCalendarService } from '@features/academic-calendar/academic-calendar.service';
import { SchoolYearResponse } from '@features/academic-calendar/academic-calendar.types';
import { courseSectionBadge } from '@features/enrollment/utils/enrollment-presentation';
import { GradingScopeService, ScopeSubject } from '@features/grading/grading-scope.service';
import { SchedulingService } from '@features/scheduling/scheduling.service';
import { DAY_OF_WEEK_LABEL, ScheduleSlotResponse } from '@features/scheduling/scheduling.types';
import {
  slotCourseLabel,
  slotSubjectLabel,
  slotTeacherLabel,
  timeLabel,
} from '@features/scheduling/utils/scheduling-presentation';
import { IconComponent } from '@shared/icon/icon.component';

const SHORT_DAY_LABEL: Readonly<Record<number, string>> = {
  1: 'Lun',
  2: 'Mar',
  3: 'Mié',
  4: 'Jue',
  5: 'Vie',
  6: 'Sáb',
  7: 'Dom',
};

interface SlotFrame {
  readonly start: string;
  readonly end: string;
}

/**
 * Vista docente de los horarios: solo los bloques de su alcance, sin los seis
 * filtros de administración. La renderiza `ScheduleSlotsListComponent` cuando
 * la sesión es `Role.Teacher`.
 */
@Component({
  selector: 'stl-mi-horario',
  imports: [NgTemplateOutlet, IconComponent],
  templateUrl: './mi-horario.component.html',
  styleUrl: './mi-horario.component.scss',
})
export class MiHorarioComponent implements OnInit {
  private readonly scheduling = inject(SchedulingService);
  private readonly academicCalendar = inject(AcademicCalendarService);
  private readonly scope = inject(GradingScopeService);
  private readonly router = inject(Router);
  private readonly destroyRef = inject(DestroyRef);

  protected readonly slots = signal<ScheduleSlotResponse[]>([]);
  protected readonly schoolYear = signal<SchoolYearResponse | null>(null);
  protected readonly loading = signal(false);
  protected readonly loadError = signal<string | null>(null);

  /** Alcance por materia: permite marcar las clases de especialistas en la sección. */
  protected readonly writableSubjectIds = signal<ReadonlySet<string>>(new Set<string>());
  protected readonly hasReadOnlySubjects = signal(false);
  protected readonly scopeLoaded = signal(false);

  protected readonly viewMode = signal<'week' | 'list'>('week');
  /** `getDay()` devuelve 0 para domingo: se normaliza a lunes (1). */
  protected readonly selectedDay = signal<number>(new Date().getDay() || 1);

  // Helpers compartidos de presentación, expuestos a la plantilla.
  protected readonly time = timeLabel;
  protected readonly courseName = slotCourseLabel;
  protected readonly subjectName = slotSubjectLabel;
  protected readonly teacherName = slotTeacherLabel;

  protected readonly isGuide = computed(
    () => this.scope.isHomeroom() || this.hasReadOnlySubjects(),
  );

  /** Lunes a viernes siempre; sábado y domingo solo si hay bloques. */
  protected readonly days = computed(() => {
    const present = new Set(this.slots().map((slot) => slot.day_of_week));
    const days = [1, 2, 3, 4, 5];
    if (present.has(6)) days.push(6);
    if (present.has(7)) days.push(7);
    return days;
  });

  protected readonly visibleDay = computed(() => {
    const preferred = this.selectedDay();
    return this.days().includes(preferred) ? preferred : (this.days()[0] ?? 1);
  });

  /** Franjas únicas ordenadas por inicio y fin (tabular en la grilla). */
  protected readonly franjas = computed<SlotFrame[]>(() => {
    const frames = new Map<string, SlotFrame>();
    for (const slot of this.slots()) {
      const key = `${slot.starts_at}|${slot.ends_at}`;
      if (!frames.has(key)) {
        frames.set(key, { start: slot.starts_at, end: slot.ends_at });
      }
    }
    return [...frames.values()].sort(
      (a, b) => a.start.localeCompare(b.start) || a.end.localeCompare(b.end),
    );
  });

  protected readonly contextLabel = computed(() => {
    const slots = this.slots();
    const year =
      this.schoolYear()?.name ?? slots[0]?.school_year?.name ?? 'Año escolar vigente';
    if (slots.length === 0) {
      return year;
    }
    const courseIds = new Set(slots.map((slot) => slot.course_id));
    if (this.isGuide() && courseIds.size === 1) {
      const first = slots[0]!;
      const badge = courseSectionBadge(
        first.course?.academic_level_name,
        first.course?.section ?? '',
      );
      return `${badge} · ${year}`;
    }
    const subjects = new Set(
      slots
        .filter((slot) => this.writableSubjectIds().has(slot.course_subject_id))
        .map((slot) => slotSubjectLabel(slot)),
    );
    if (!this.isGuide() && subjects.size === 1) {
      return `${[...subjects][0]} · ${year}`;
    }
    return year;
  });

  protected readonly note = computed(() =>
    this.isGuide()
      ? 'Muestra los bloques de tu sección y tus materias asignadas'
      : 'Muestra únicamente tus bloques asignados',
  );

  ngOnInit(): void {
    this.reload();
  }

  protected reload(): void {
    this.loadError.set(null);
    this.loading.set(true);
    this.academicCalendar
      .listSchoolYears({ status: 'active', page: 1, page_size: 10 })
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (page) => {
          const active = page.items[0] ?? null;
          this.schoolYear.set(active);
          this.loadSlots(active?.id);
        },
        error: (err: unknown) => this.fail(err),
      });
  }

  private loadSlots(schoolYearId: string | undefined): void {
    fetchAllPages((page) =>
      this.scheduling.listScheduleSlots({
        ...(schoolYearId ? { school_year_id: schoolYearId } : {}),
        page,
        page_size: 25,
      }),
    )
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (all) => {
          this.slots.set(
            [...all].sort(
              (a, b) =>
                a.day_of_week - b.day_of_week ||
                a.starts_at.localeCompare(b.starts_at) ||
                a.ends_at.localeCompare(b.ends_at),
            ),
          );
          this.loading.set(false);
          this.loadScope();
        },
        error: (err: unknown) => this.fail(err),
      });
  }

  /** Cruza el alcance de calificaciones para detectar clases de especialidad. */
  private loadScope(): void {
    const courseIds = [...new Set(this.slots().map((slot) => slot.course_id))];
    if (courseIds.length === 0) {
      this.scopeLoaded.set(true);
      return;
    }
    forkJoin(courseIds.map((courseId) => this.scope.courseSubjects(courseId).pipe(take(1))))
      .pipe(takeUntilDestroyed(this.destroyRef))
      .subscribe({
        next: (groups: ScopeSubject[][]) => {
          const writable = new Set<string>();
          let readOnly = false;
          for (const group of groups) {
            for (const subject of group) {
              if (subject.can_write) {
                writable.add(subject.id);
              } else {
                readOnly = true;
              }
            }
          }
          this.writableSubjectIds.set(writable);
          this.hasReadOnlySubjects.set(readOnly);
          this.scopeLoaded.set(true);
        },
        error: () => this.scopeLoaded.set(true),
      });
  }

  private fail(err: unknown): void {
    this.loading.set(false);
    this.loadError.set(
      getApiErrorStatus(err) === 0
        ? 'No se pudo conectar con el servidor. Comprueba la conexión a la red y vuelve a intentarlo.'
        : getApiErrorMessage(err, 'No se pudo cargar tu horario.'),
    );
  }

  protected setView(mode: 'week' | 'list'): void {
    this.viewMode.set(mode);
  }

  protected selectDay(day: number): void {
    this.selectedDay.set(day);
  }

  protected dayLabel(day: number): string {
    return DAY_OF_WEEK_LABEL[day] ?? `Día ${day}`;
  }

  protected shortDayLabel(day: number): string {
    return SHORT_DAY_LABEL[day] ?? `Día ${day}`;
  }

  protected frameLabel(frame: SlotFrame): string {
    return `${timeLabel(frame.start)}–${timeLabel(frame.end)}`;
  }

  protected termLabel(slot: ScheduleSlotResponse): string {
    return slot.term?.name ?? 'Sin lapso específico';
  }

  protected slotsForDay(day: number): ScheduleSlotResponse[] {
    return this.slots().filter((slot) => slot.day_of_week === day);
  }

  protected slotsForFrame(frame: SlotFrame, day: number): ScheduleSlotResponse[] {
    return this.slots().filter(
      (slot) =>
        slot.day_of_week === day &&
        slot.starts_at === frame.start &&
        slot.ends_at === frame.end,
    );
  }

  /** Badge discreto: la guía ve de especialista una materia que no puede escribir. */
  protected isSpecialistBlock(slot: ScheduleSlotResponse): boolean {
    return (
      this.scopeLoaded() &&
      this.isGuide() &&
      !this.writableSubjectIds().has(slot.course_subject_id)
    );
  }

  /** Deep-link sin `term_id` cuando no hay lapso resuelto. */
  protected openGradebook(slot: ScheduleSlotResponse): void {
    const courseSubjectId = slot.course_subject_id;
    if (!courseSubjectId) {
      return;
    }
    const termId = this.scope.openTermId(courseSubjectId);
    const queryParams = termId
      ? { course_subject_id: courseSubjectId, term_id: termId }
      : { course_subject_id: courseSubjectId };
    void this.router.navigate(['/grading/gradebook'], { queryParams });
  }
}
