// =============================================================================
// Enrollment presentation helpers
// =============================================================================
// Helpers compartidos por las listas y los details del feature enrollment.
// Mantiene consistente el render de status, régimen derivado y fechas; si
// cambia un enum o un formato, se actualiza aquí y se propaga a las 5 listas y
// los 5 details.
// =============================================================================

import {
  ENROLLMENT_STATUS_LABEL,
  ENROLLMENT_STATUS_TONE,
  GRADING_REGIME_LABEL,
  EnrollmentCourseSummary,
} from '../enrollment.types';
import { parseLocalDate } from '@core/utils/local-date';

export function enrollmentStatusLabel(s: string): string {
  return (ENROLLMENT_STATUS_LABEL as Record<string, string>)[s] ?? s;
}

/// "Nivel · Sección X" con el nivel legible; nunca IDs crudos.
export function courseLabel(course: EnrollmentCourseSummary | null | undefined): string {
  if (!course) return '—';
  return `${course.academic_level_name ?? 'Curso'} · Sección ${course.section}`;
}

/// "4.º Grado «A»" para tarjetas y selectores de alcance docente.
export function courseSectionBadge(
  levelName: string | null | undefined,
  section: string,
): string {
  return `${levelName || 'Curso'} «${section}»`;
}

/// «4.º Grado · Sección B» / «1.er Nivel · Sección Única» para flujos de
/// promoción, donde la letra cruda («U») no es lenguaje de colegio.
export function courseSectionText(
  levelName: string | null | undefined,
  section: string,
): string {
  const label = section.trim().toUpperCase() === 'U' ? 'Única' : section;
  return `${levelName || 'Curso'} · Sección ${label}`;
}

export function enrollmentStatusTone(s: string): string {
  return (
    (ENROLLMENT_STATUS_TONE as Record<string, string>)[s] ??
    'bg-(--stl-sunken) text-(--stl-ink-muted)'
  );
}

/// Régimen de calificación derivado de la etapa (solo lectura).
export function gradingRegimeLabel(s: string): string {
  return (GRADING_REGIME_LABEL as Record<string, string>)[s] ?? s;
}

/// DD/MM/AAAA seguro para fechas nulas.
export function formatDate(iso: string | null | undefined): string {
  if (!iso) return '—';
  return new Intl.DateTimeFormat('es-VE', {
    day: '2-digit',
    month: '2-digit',
    year: 'numeric',
  }).format(parseLocalDate(iso));
}
