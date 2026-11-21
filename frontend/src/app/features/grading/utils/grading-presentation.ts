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

import {
  AnnualResultStatus,
  DescriptiveProgress,
  EvaluationStatus,
  FinalLetter,
  QualitativeEbra,
} from '../grading.types';
import { GRADING_REGIME_LABEL, GradingRegime } from '@features/enrollment/enrollment.types';
import { parseLocalDate } from '@core/utils/local-date';

const EVALUATION_STATUS_LABELS: Record<EvaluationStatus, string> = {
  draft: 'Borrador',
  published: 'Publicada',
  closed: 'Cerrada',
  cancelled: 'Cancelada',
};

/** Badge del DS cerrado: tinted + borde 1 px, tokens Academic/Academic Dark. */
const badge = (key: string): string => `stl-badge stl-badge--${key}`;

const EVALUATION_STATUS_TONES: Record<EvaluationStatus, string> = {
  draft: badge('status-draft'),
  published: badge('status-published'),
  closed: badge('status-closed'),
  cancelled: badge('status-cancelled'),
};

const QUALITATIVE_GRADE_LABELS: Record<QualitativeEbra, string> = {
  E: 'E — Excelente',
  B: 'B — Bien',
  R: 'R — Regular',
  A: 'A — Aceptable',
};

const DESCRIPTIVE_PROGRESS_LABELS: Record<DescriptiveProgress, string> = {
  initiated: 'Iniciado',
  in_progress: 'En proceso',
  consolidated: 'Consolidado',
};

const DESCRIPTIVE_PROGRESS_TONES: Record<DescriptiveProgress, string> = {
  initiated: badge('progress-initiated'),
  in_progress: badge('progress-in_progress'),
  consolidated: badge('progress-consolidated'),
};

/** Orden académico estricto E → B → R → A (tokens grade.excelente…aceptable). */
const QUALITATIVE_GRADE_TONES: Record<QualitativeEbra, string> = {
  E: badge('grade-excelente'),
  B: badge('grade-bien'),
  R: badge('grade-regular'),
  A: badge('grade-aceptable'),
};

const ANNUAL_STATUS_LABELS: Record<AnnualResultStatus, string> = {
  in_progress: 'En curso',
  promoted: 'Promovido',
  passed: 'Aprobado',
  in_remediation: 'En reparación',
  passed_remediation: 'Aprobado por reparación',
  failed: 'Aplazado',
};

const ANNUAL_STATUS_TONES: Record<AnnualResultStatus, string> = {
  in_progress: badge('status-draft'),
  promoted: badge('quant-pass'),
  passed: badge('quant-pass'),
  in_remediation: badge('quant-attention'),
  passed_remediation: badge('status-published'),
  failed: badge('quant-fail'),
};

const FINAL_LETTER_LABELS: Record<FinalLetter, string> = {
  A: 'A — Alcanzó todas las competencias',
  B: 'B — Alcanzó la mayoría',
  C: 'C — Alcanzó las competencias básicas',
  D: 'D — Alcanzó algunas competencias',
  E: 'E — No alcanzó las competencias mínimas',
};

const FINAL_LETTER_TONES: Record<FinalLetter, string> = {
  A: badge('final-a'),
  B: badge('final-b'),
  C: badge('final-c'),
  D: badge('final-d'),
  E: badge('final-e'),
};

/** Etiqueta humana del estado de una evaluación. */
export function evaluationStatusLabel(status: EvaluationStatus): string {
  return EVALUATION_STATUS_LABELS[status] ?? status;
}

/** Clase de Tailwind para el badge de status de evaluación. */
export function evaluationStatusTone(status: EvaluationStatus): string {
  return EVALUATION_STATUS_TONES[status] ?? badge('status-draft');
}

/** Etiqueta humana de la letra EBRA. */
export function qualitativeGradeLabel(letter: QualitativeEbra): string {
  return QUALITATIVE_GRADE_LABELS[letter] ?? letter;
}

/** Etiqueta humana del progreso descriptivo de Preescolar. */
export function descriptiveProgressLabel(progress: DescriptiveProgress): string {
  return DESCRIPTIVE_PROGRESS_LABELS[progress] ?? progress;
}

/** Clase de Tailwind para el badge de progreso descriptivo. */
export function descriptiveProgressTone(progress: DescriptiveProgress): string {
  return (
    DESCRIPTIVE_PROGRESS_TONES[progress] ??
    badge('status-draft')
  );
}

/** Clase de Tailwind para el badge de letra EBRA. */
export function qualitativeGradeTone(letter: QualitativeEbra): string {
  return QUALITATIVE_GRADE_TONES[letter] ?? badge('status-draft');
}

/** Etiqueta humana del estado del resultado anual. */
export function annualStatusLabel(status: AnnualResultStatus): string {
  return ANNUAL_STATUS_LABELS[status] ?? status;
}

/** Clase de Tailwind para el badge del estado anual. */
export function annualStatusTone(status: AnnualResultStatus): string {
  return ANNUAL_STATUS_TONES[status] ?? badge('status-draft');
}

/** Etiqueta humana del literal final anual de Primaria. */
export function finalLetterLabel(letter: FinalLetter): string {
  return FINAL_LETTER_LABELS[letter] ?? letter;
}

/** Clase de Tailwind para el badge del literal final. */
export function finalLetterTone(letter: FinalLetter): string {
  return FINAL_LETTER_TONES[letter] ?? badge('status-draft');
}

/** Clase de Tailwind para el badge de nota cuantitativa (1–20, escala VE). */
export function quantitativeGradeTone(value: string | null): string {
  if (!value) return badge('status-draft');
  const n = Number(value);
  if (Number.isNaN(n)) return badge('status-draft');
  if (n < 10) return badge('quant-fail');
  if (n < 15) return badge('quant-attention');
  return badge('quant-pass');
}

/** Render compuesto de una nota: `15.50 (R)` si tiene ambas; solo la
 *  presente si solo tiene una; el progreso descriptivo de Preescolar si no hay
 *  numérica ni EBRA; '—' si no tiene ninguna. */
export function formatGrade(
  quantitative: string | null,
  qualitative: QualitativeEbra | null,
  descriptive: DescriptiveProgress | null = null,
): string {
  if (quantitative && qualitative) {
    return `${quantitative} (${qualitative})`;
  }
  if (quantitative) return quantitative;
  if (qualitative) return qualitative;
  if (descriptive) return descriptiveProgressLabel(descriptive);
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
  const date = parseLocalDate(iso);
  if (Number.isNaN(date.getTime())) return iso;
  const dd = String(date.getDate()).padStart(2, '0');
  const mm = String(date.getMonth() + 1).padStart(2, '0');
  const yy = date.getFullYear();
  const hh = String(date.getHours()).padStart(2, '0');
  const mi = String(date.getMinutes()).padStart(2, '0');
  return `${dd}/${mm}/${yy} ${hh}:${mi}`;
}

/** Etiqueta humana del régimen de calificación derivado de la etapa. */
export function gradingRegimeLabel(regime: string | null | undefined): string {
  if (!regime) return '—';
  return GRADING_REGIME_LABEL[regime as GradingRegime] ?? regime;
}
