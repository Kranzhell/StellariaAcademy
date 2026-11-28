import { describe, expect, it } from 'vitest';

import { isNextLevel, isSameLevel, nextLevel } from './expected-level';

describe('progresión oficial (ADR-0025)', () => {
  it('encadena los 3 niveles y los 6 grados hasta el egreso', () => {
    let current = { stage: 'preschool', level_number: 1 };
    const seen = [current];
    for (let i = 0; i < 8; i += 1) {
      const next = nextLevel(current);
      expect(next).not.toBeNull();
      current = next!;
      seen.push(current);
    }
    expect(seen).toHaveLength(9);
    expect(seen[2]).toEqual({ stage: 'preschool', level_number: 3 });
    expect(seen[3]).toEqual({ stage: 'primary', level_number: 1 });
    expect(seen[8]).toEqual({ stage: 'primary', level_number: 6 });
    expect(nextLevel(current)).toBeNull();
  });

  it('reconoce el salto de 3.er Nivel a 1.er Grado y el mismo nivel', () => {
    const third = { stage: 'preschool', level_number: 3 };
    const firstGrade = { stage: 'primary', level_number: 1 };
    expect(isNextLevel(third, firstGrade)).toBe(true);
    expect(isSameLevel(third, firstGrade)).toBe(false);
    expect(isNextLevel(firstGrade, firstGrade)).toBe(false);
    expect(isSameLevel(firstGrade, firstGrade)).toBe(true);
  });

  it('no prolifera el bachillerato legacy', () => {
    expect(nextLevel({ stage: 'high_school', level_number: 1 })).toBeNull();
  });
});
