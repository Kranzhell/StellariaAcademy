
import {
  AnnualResultStatus,
  DescriptiveProgress,
  EvaluationStatus,
  FinalLetter,
  QualitativeEbra,
} from '@core/models/grading.types';
import { GRADING_REGIME_LABEL, GradingRegime } from '@core/models/enrollment.types';
import { parseLocalDate } from '@core/utils/local-date';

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
  failed: 'Aplazado',
};

const ANNUAL_STATUS_TONES: Record<AnnualResultStatus, string> = {
  in_progress: badge('status-draft'),
  promoted: badge('quant-pass'),
  passed: badge('quant-pass'),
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

export function evaluationStatusTone(status: EvaluationStatus): string {
  return EVALUATION_STATUS_TONES[status] ?? badge('status-draft');
}

export function qualitativeGradeLabel(letter: QualitativeEbra): string {
  return QUALITATIVE_GRADE_LABELS[letter] ?? letter;
}

export function descriptiveProgressLabel(progress: DescriptiveProgress): string {
  return DESCRIPTIVE_PROGRESS_LABELS[progress] ?? progress;
}

export function descriptiveProgressTone(progress: DescriptiveProgress): string {
  return (
    DESCRIPTIVE_PROGRESS_TONES[progress] ??
    badge('status-draft')
  );
}

export function qualitativeGradeTone(letter: QualitativeEbra): string {
  return QUALITATIVE_GRADE_TONES[letter] ?? badge('status-draft');
}

export function annualStatusLabel(status: AnnualResultStatus): string {
  return ANNUAL_STATUS_LABELS[status] ?? status;
}

export function annualStatusTone(status: AnnualResultStatus): string {
  return ANNUAL_STATUS_TONES[status] ?? badge('status-draft');
}

export function finalLetterLabel(letter: FinalLetter): string {
  return FINAL_LETTER_LABELS[letter] ?? letter;
}

export function finalLetterTone(letter: FinalLetter): string {
  return FINAL_LETTER_TONES[letter] ?? badge('status-draft');
}

export function formatDate(iso: string | null): string {
  if (!iso) return '—';
  const [y, m, d] = iso.split('-');
  if (!y || !m || !d) return iso;
  return `${d}/${m}/${y}`;
}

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

export function gradingRegimeLabel(regime: string | null | undefined): string {
  if (!regime) return '—';
  return GRADING_REGIME_LABEL[regime as GradingRegime] ?? regime;
}
