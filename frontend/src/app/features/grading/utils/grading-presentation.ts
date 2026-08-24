// =============================================================================
// Grading presentation helpers
// =============================================================================
// Helpers compartidos por las 3 listas (evaluations, grades, term-results)
// y los 3 details del feature grading. Mantienen consistente el render de
// notas, labels de status y fechas en cada tarjeta y fila de detalle.
//
// Convenciones:
// - Notas cuantitativas: Venezuela 0–20, dos decimales.
// - Notas cualitativas: E / B / R / A / C / D (ver `QualitativeGrade` en
//   `grading.types.ts`).
// - Fechas: la API devuelve ISO `YYYY-MM-DD` y RFC3339; aquí se rendea
//   DD/MM/YYYY y DD/MM/YYYY HH:MM para display local.
// =============================================================================

import {
  EvaluationStatus,
  QualitativeGrade,
} from '../grading.types';
import { GradingScale, GRADING_SCALE_LABEL } from '@features/enrollment/enrollment.types';

const EVALUATION_STATUS_LABELS: Record<EvaluationStatus, string> = {
  draft: 'Borrador',
  published: 'Publicada',
  closed: 'Cerrada',
  cancelled: 'Cancelada',
};

const EVALUATION_STATUS_TONES: Record<EvaluationStatus, string> = {
  draft: 'bg-warning-300 text-warning-700',
  published: 'bg-brand-300 text-brand-700',
  closed: 'bg-(--color-surface-sunken) text-(--color-text-muted)',
  cancelled: 'bg-(--color-danger-soft) text-(--color-danger)',
};

const QUALITATIVE_GRADE_LABELS: Record<QualitativeGrade, string> = {
  E: 'E — Excelente',
  B: 'B — Bueno',
  R: 'R — Regular',
  A: 'A — Aprobado',
  C: 'C — Condicionado',
  D: 'D — Deficiente',
};

const QUALITATIVE_GRADE_TONES: Record<QualitativeGrade, string> = {
  E: 'bg-brand-600 text-neutral-0',
  B: 'bg-brand-500 text-neutral-0',
  R: 'bg-warning-300 text-warning-700',
  A: 'bg-brand-300 text-brand-700',
  C: 'bg-warning-300 text-warning-700',
  D: 'bg-(--color-danger-soft) text-(--color-danger)',
};

/** Etiqueta humana del estado de una evaluación. */
export function evaluationStatusLabel(status: EvaluationStatus): string {
  return EVALUATION_STATUS_LABELS[status] ?? status;
}

/** Clase de Tailwind para el badge de status de evaluación. */
export function evaluationStatusTone(status: EvaluationStatus): string {
  return EVALUATION_STATUS_TONES[status] ?? 'bg-(--color-surface-sunken) text-(--color-text-muted)';
}

/** Etiqueta humana de la letra cualitativa. */
export function qualitativeGradeLabel(letter: QualitativeGrade): string {
  return QUALITATIVE_GRADE_LABELS[letter] ?? letter;
}

/** Clase de Tailwind para el badge de letra cualitativa. */
export function qualitativeGradeTone(letter: QualitativeGrade): string {
  return QUALITATIVE_GRADE_TONES[letter] ?? 'bg-(--color-surface-sunken) text-(--color-text-muted)';
}

/** Clase de Tailwind para el badge de nota cuantitativa (0-20 escala VE). */
export function quantitativeGradeTone(value: string | null): string {
  if (!value) return 'bg-(--color-surface-sunken) text-(--color-text-muted)';
  const n = Number(value);
  if (Number.isNaN(n)) return 'bg-(--color-surface-sunken) text-(--color-text-muted)';
  if (n < 10) return 'bg-(--color-danger-soft) text-(--color-danger)';
  if (n < 15) return 'bg-warning-300 text-warning-700';
  return 'bg-brand-600 text-neutral-0';
}

/** Render compuesto de una nota: `15.50 (R)` si tiene ambas; solo la
 *  presente si solo tiene una; '—' si no tiene ninguna. */
export function formatGrade(
  quantitative: string | null,
  qualitative: QualitativeGrade | null,
): string {
  if (quantitative && qualitative) {
    return `${quantitative} (${qualitative})`;
  }
  if (quantitative) return quantitative;
  if (qualitative) return qualitative;
  return '—';
}

/** DD/MM/YYYY a partir de un string ISO `YYYY-MM-DD`. Devuelve `—` si vacío. */
export function formatDate(iso: string | null): string {
  if (!iso) return '—';
  const [y, m, d] = iso.split('-');
  if (!y || !m || !d) return iso;
  return `${d}/${m}/${y}`;
}

/** DD/MM/YYYY HH:MM a partir de un RFC3339. Devuelve `—` si vacío. */
export function formatDateTime(iso: string | null): string {
  if (!iso) return '—';
  const date = new Date(iso);
  if (Number.isNaN(date.getTime())) return iso;
  const dd = String(date.getDate()).padStart(2, '0');
  const mm = String(date.getMonth() + 1).padStart(2, '0');
  const yy = date.getFullYear();
  const hh = String(date.getHours()).padStart(2, '0');
  const mi = String(date.getMinutes()).padStart(2, '0');
  return `${dd}/${mm}/${yy} ${hh}:${mi}`;
}

/** Etiqueta humana de la escala de calificación (string que viene del
 *  wire — Iter 22 lo expone el backend por `course_subject.grading_scale`
 *  y `academic_levels.default_grading_scale`).
 *  Devuelve el string crudo si no es uno de los 3 valores conocidos
 *  para no perder información. */
export function gradingScaleLabel(scale: string | null | undefined): string {
  if (!scale) return '—';
  return GRADING_SCALE_LABEL[scale as GradingScale] ?? scale;
}
