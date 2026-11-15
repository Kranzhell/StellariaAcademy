// =============================================================================
// Scheduling presentation helpers
// =============================================================================
// Helpers compartidos por las listas y los details del feature scheduling.
// Mantiene consistente el render de labels y formatos de tiempo.
// =============================================================================

import { DAY_OF_WEEK_LABEL, ScheduleSlotResponse } from '../scheduling.types';
import { personDisplayName } from '@core/utils/person-name';
import { parseLocalDate } from '@core/utils/local-date';

/** Etiqueta humana para el día de la semana (1 = lunes … 7 = domingo). */
export function dayOfWeekLabel(n: number | null | undefined): string {
  if (n === null || n === undefined) return '—';
  return (DAY_OF_WEEK_LABEL as Record<number, string>)[n] ?? `Día ${n}`;
}

/** HH:MM seguro para `starts_at` / `ends_at` que vienen como `NaiveTime` (HH:MM:SS). */
export function timeLabel(value: string | null | undefined): string {
  if (!value) return '—';
  // backend devuelve HH:MM:SS (NaiveTime); cortamos a HH:MM
  return value.slice(0, 5);
}

/** Normaliza "HH:MM" del input nativo al formato canónico de `NaiveTime`. */
export function toApiTime(value: string): string {
  const trimmed = value.trim();
  return trimmed.length === 5 ? `${trimmed}:00` : trimmed;
}

/** `end` debe ser estrictamente posterior a `start` (ambos HH:MM o HH:MM:SS). */
export function isValidTimeRange(start: string, end: string): boolean {
  if (!start || !end) {
    return false;
  }
  return toApiTime(end) > toApiTime(start);
}

export function formatDateTime(iso: string | null | undefined): string {
  if (!iso) return '—';
  return new Intl.DateTimeFormat('es-VE', {
    day: '2-digit',
    month: '2-digit',
    year: 'numeric',
    hour: '2-digit',
    minute: '2-digit',
  }).format(parseLocalDate(iso));
}

/** "Nivel · Sección X" del curso del bloque; nunca IDs crudos. */
export function slotCourseLabel(slot: ScheduleSlotResponse): string {
  const course = slot.course;
  if (!course) return '—';
  return `${course.academic_level_name ?? 'Curso'} · Sección ${course.section}`;
}

/** Nombre de la materia del bloque. */
export function slotSubjectLabel(slot: ScheduleSlotResponse): string {
  return slot.course_subject?.subject_name ?? 'Materia';
}

/** Nombre legible del docente del bloque. */
export function slotTeacherLabel(slot: ScheduleSlotResponse): string {
  const assignment = slot.teacher_assignment;
  return personDisplayName(
    assignment?.first_names,
    assignment?.last_names,
    assignment ? 'Docente' : 'Sin docente',
  );
}