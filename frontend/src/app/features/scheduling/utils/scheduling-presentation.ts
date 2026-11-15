// =============================================================================
// Scheduling presentation helpers
// =============================================================================
// Helpers compartidos por las listas y los details del feature scheduling.
// Mantiene consistente el render de labels y formatos de tiempo.
// =============================================================================

import { DAY_OF_WEEK_LABEL } from '../scheduling.types';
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