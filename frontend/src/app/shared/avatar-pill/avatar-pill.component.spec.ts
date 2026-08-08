import { formatRelative } from './avatar-pill.component';

describe('formatRelative', () => {
  // Margen generoso: formatRelative usa Date.now() internamente, asi
  // que entre la captura del 'now' del test y la ejecucion hay algunos
  // milisegundos. Sumamos 1 minuto de holgura para que las aserciones
  // no dependan del reloj.
  const now = Date.now() + 60_000;

  it('returns null for null input', () => {
    expect(formatRelative(null)).toBeNull();
  });

  it('returns "Expirada" for a past date', () => {
    expect(formatRelative(new Date(Date.now() - 1000))).toBe('Expirada');
  });

  it('formats under 60 minutes as "en X min"', () => {
    expect(formatRelative(new Date(Date.now() + 5 * 60_000))).toBe('en 5 min');
    expect(formatRelative(new Date(Date.now() + 59 * 60_000))).toBe('en 59 min');
  });

  it('formats under 24 hours as "en X h Y min"', () => {
    expect(formatRelative(new Date(Date.now() + 65 * 60_000))).toBe('en 1 h 5 min');
    expect(formatRelative(new Date(Date.now() + 4 * 60 * 60_000 + 23 * 60_000))).toBe(
      'en 4 h 23 min',
    );
  });

  it('formats under 48 hours as "mañana HH:MM"', () => {
    const tomorrow = new Date(Date.now() + 30 * 60 * 60_000);
    tomorrow.setHours(17, 30, 0, 0);
    const label = formatRelative(tomorrow);
    expect(label).toMatch(/^mañana \d{2}:\d{2}$/);
  });
});