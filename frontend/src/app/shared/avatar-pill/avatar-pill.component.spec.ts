import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import { formatRelative } from './avatar-pill.component';

describe('formatRelative', () => {
  // Reloj fijo: `formatRelative` calcula `Math.floor(diffMs / 60_000)` contra
  // `Date.now()`. Si cada target se construye con un `Date.now()` distinto,
  // el milisegundo que transcurre entre líneas puede hacer que 65 min exactos
  // se redondeen a 1 h 4 min (flaky). Un único instante compartido lo evita.
  const NOW = new Date('2026-11-21T12:00:00Z');
  const fromNow = (ms: number): Date => new Date(NOW.getTime() + ms);

  beforeEach(() => {
    vi.useFakeTimers();
    vi.setSystemTime(NOW);
  });

  afterEach(() => {
    vi.useRealTimers();
  });

  it('returns null for null input', () => {
    expect(formatRelative(null)).toBeNull();
  });

  it('returns "Expirada" for a past date', () => {
    expect(formatRelative(fromNow(-1000))).toBe('Expirada');
  });

  it('formats under 60 minutes as "en X min"', () => {
    expect(formatRelative(fromNow(5 * 60_000))).toBe('en 5 min');
    expect(formatRelative(fromNow(59 * 60_000))).toBe('en 59 min');
  });

  it('formats under 24 hours as "en X h Y min"', () => {
    expect(formatRelative(fromNow(65 * 60_000))).toBe('en 1 h 5 min');
    expect(formatRelative(fromNow(4 * 60 * 60_000 + 23 * 60_000))).toBe('en 4 h 23 min');
  });

  it('formats under 48 hours as "mañana HH:MM"', () => {
    // +30 h cae siempre en la ventana [24 h, 48 h) con el reloj fijo.
    const label = formatRelative(fromNow(30 * 60 * 60_000));
    expect(label).toMatch(/^mañana \d{2}:\d{2}$/);
  });
});
