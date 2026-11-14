import { formatRelative } from './avatar-pill.component';

describe('formatRelative', () => {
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
    // now + 30 h cae siempre en la ventana [24 h, 48 h). Fijar una hora
    // concreta (p. ej. 17:30) podia dejar el destino a menos de 24 h
    // segun la hora local de ejecucion, cambiando de rama.
    const tomorrow = new Date(Date.now() + 30 * 60 * 60_000);
    const label = formatRelative(tomorrow);
    expect(label).toMatch(/^mañana \d{2}:\d{2}$/);
  });
});