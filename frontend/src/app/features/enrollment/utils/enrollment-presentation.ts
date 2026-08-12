// =============================================================================
// Enrollment presentation helpers
// =============================================================================
// Helpers compartidos por las listas y los details del feature enrollment.
// Mantiene consistente el render de status, fechas y labels; si cambia un
// enum o un formato, se actualiza aquí y se propaga a las 5 listas y los
// 5 details.
// =============================================================================

import {
  ENROLLMENT_STATUS_LABEL,
  ENROLLMENT_STATUS_TONE,
  GRADING_SCALE_LABEL,
  GradingScale,
} from '../enrollment.types';

export function enrollmentStatusLabel(s: string): string {
  return (ENROLLMENT_STATUS_LABEL as Record<string, string>)[s] ?? s;
}

export function enrollmentStatusTone(s: string): string {
  return (ENROLLMENT_STATUS_TONE as Record<string, string>)[s] ?? 'bg-(--color-surface-sunken) text-(--color-text-muted)';
}

export function gradingScaleLabel(s: string): string {
  return (GRADING_SCALE_LABEL as Record<string, string>)[s] ?? s;
}

/** Indica si una escala es cuantitativa (1–20) o cualitativa. */
export function isQuantitativeScale(s: string): boolean {
  return s === 'quantitative_1_20';
}

export const KNOWN_GRADING_SCALES: readonly GradingScale[] = [
  'quantitative_1_20',
  'qualitative_letters_a_e',
  'qualitative_descriptive_ebra',
];

/** DD/MM/AAAA seguro para fechas nulas. */
export function formatDate(iso: string | null | undefined): string {
  if (!iso) return '—';
  return new Intl.DateTimeFormat('es-VE', {
    day: '2-digit',
    month: '2-digit',
    year: 'numeric',
  }).format(new Date(iso));
}

export function formatDateTime(iso: string | null | undefined): string {
  if (!iso) return '—';
  return new Intl.DateTimeFormat('es-VE', {
    day: '2-digit',
    month: '2-digit',
    year: 'numeric',
    hour: '2-digit',
    minute: '2-digit',
  }).format(new Date(iso));
}