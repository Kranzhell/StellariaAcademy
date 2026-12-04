
import { DAY_OF_WEEK_LABEL, ScheduleSlotResponse } from '../scheduling.types';
import { personDisplayName } from '@core/utils/person-name';
import { parseLocalDate } from '@core/utils/local-date';

export function dayOfWeekLabel(n: number | null | undefined): string {
  if (n === null || n === undefined) return '—';
  return (DAY_OF_WEEK_LABEL as Record<number, string>)[n] ?? `Día ${n}`;
}

export function timeLabel(value: string | null | undefined): string {
  if (!value) return '—';
  return value.slice(0, 5);
}

export function toApiTime(value: string): string {
  const trimmed = value.trim();
  return trimmed.length === 5 ? `${trimmed}:00` : trimmed;
}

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

export function slotCourseLabel(slot: ScheduleSlotResponse): string {
  const course = slot.course;
  if (!course) return '—';
  return `${course.academic_level_name ?? 'Curso'} · Sección ${course.section}`;
}

export function slotSubjectLabel(slot: ScheduleSlotResponse): string {
  return slot.course_subject?.subject_name ?? 'Materia';
}

export function slotTeacherLabel(slot: ScheduleSlotResponse): string {
  const assignment = slot.teacher_assignment;
  return personDisplayName(
    assignment?.first_names,
    assignment?.last_names,
    assignment ? 'Docente' : 'Sin docente',
  );
}