// =============================================================================
// Grading presentation helpers
// =============================================================================
// Helpers compartidos por las listas y detalles del feature grading.
//
// Convenciones:
// - Notas cuantitativas: Venezuela 1.00–20.00 (el 0 no existe), dos decimales.
// - Letras EBRA de Primaria: E / B / R / A.
// - Fechas: la API devuelve ISO `YYYY-MM-DD` y RFC3339; aquí se rendea
//   DD/MM/YYYY y DD/MM/YYYY HH:MM para display local.
// =============================================================================

import { EvaluationStatus, QualitativeEbra } from '../grading.types';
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

const QUALITATIVE_GRADE_LABELS: Record<QualitativeEbra, string> = {
  E: 'E — Excelente',
  B: 'B — Bien',
  R: 'R — Regular',
  A: 'A — Aceptable',
};

const QUALITATIVE_GRADE_TONES: Record<QualitativeEbra, string> = {
  E: 'bg-brand-600 text-neutral-0',
  B: 'bg-brand-500 text-neutral-0',
  R: 'bg-warning-300 text-warning-700',
  A: 'bg-brand-300 text-brand-700',
};

/** Etiqueta humana del estado de una evaluación. */
export function evaluationStatusLabel(status: EvaluationStatus): string {
  return EVALUATION_STATUS_LABELS[status] ?? status;
}

/** Clase de Tailwind para el badge de status de evaluación. */
export function evaluationStatusTone(status: EvaluationStatus): string {
  return EVALUATION_STATUS_TONES[status] ?? 'bg-(--color-surface-sunken) text-(--color-text-muted)';
}

/** Etiqueta humana de la letra EBRA. */
export function qualitativeGradeLabel(letter: QualitativeEbra): string {
  return QUALITATIVE_GRADE_LABELS[letter] ?? letter;
}

/** Clase de Tailwind para el badge de letra EBRA. */
export function qualitativeGradeTone(letter: QualitativeEbra): string {
  return QUALITATIVE_GRADE_TONES[letter] ?? 'bg-(--color-surface-sunken) text-(--color-text-muted)';
}

/** Clase de Tailwind para el badge de nota cuantitativa (1–20, escala VE). */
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
  qualitative: QualitativeEbra | null,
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

/** Etiqueta humana de la escala de calificación (pendiente 6b: el backend
 *  nuevo expone el régimen derivado de la etapa, no una escala por materia). */
export function gradingScaleLabel(scale: string | null | undefined): string {
  if (!scale) return '—';
  return GRADING_SCALE_LABEL[scale as GradingScale] ?? scale;
}
