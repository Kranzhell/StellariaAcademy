import { parseLocalDate } from './local-date';

describe('parseLocalDate', () => {
  it('descompone YYYY-MM-DD en fecha local sin desfase de zona', () => {
    const date = parseLocalDate('2026-09-01');

    expect(date.getFullYear()).toBe(2026);
    expect(date.getMonth()).toBe(8);
    expect(date.getDate()).toBe(1);
    expect(date.getHours()).toBe(0);
  });

  it('conserva el día 31 de meses largos', () => {
    const date = parseLocalDate('2026-12-31');

    expect(date.getFullYear()).toBe(2026);
    expect(date.getMonth()).toBe(11);
    expect(date.getDate()).toBe(31);
  });

  it('delega en el constructor nativo cuando la cadena incluye hora', () => {
    const date = parseLocalDate('2026-09-01T15:30:00Z');

    expect(date.getTime()).toBe(new Date('2026-09-01T15:30:00Z').getTime());
  });
});
