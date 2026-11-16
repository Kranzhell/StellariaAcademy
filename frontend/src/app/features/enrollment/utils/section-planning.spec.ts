import { planSectionPreview, sectionLabel } from './section-planning';

describe('section planning', () => {
  it('labels the unique section as «Única»', () => {
    expect(sectionLabel('U')).toBe('Única');
    expect(sectionLabel('A')).toBe('A');
    expect(sectionLabel(null)).toBe('—');
  });

  it('previews the unique section when the grade has no sections', () => {
    expect(planSectionPreview([])).toEqual({ kind: 'unique' });
  });

  it('promotes a single unique section to A and creates B', () => {
    expect(planSectionPreview(['U'])).toEqual({
      kind: 'promote',
      current: 'U',
      promoted: 'A',
      next: 'B',
    });
  });

  it('takes the first free letter when there are two or more sections', () => {
    expect(planSectionPreview(['A', 'B'])).toEqual({
      kind: 'next',
      next: 'C',
      normalized: null,
    });
  });

  it('skips the reserved U when assigning letters', () => {
    expect(planSectionPreview(['A', 'B', 'C', 'D', 'E', 'F', 'G', 'H', 'I', 'J', 'K', 'L', 'M', 'N', 'O', 'P', 'Q', 'R', 'S', 'T'])).toEqual({
      kind: 'next',
      next: 'V',
      normalized: null,
    });
  });

  it('normalizes a legacy unique section before the new one', () => {
    expect(planSectionPreview(['U', 'A'])).toEqual({
      kind: 'next',
      next: 'C',
      normalized: 'B',
    });
  });

  it('reports no free letter when every letter is taken', () => {
    const letters = Array.from({ length: 26 }, (_, index) =>
      String.fromCharCode(65 + index),
    ).filter((letter) => letter !== 'U');
    expect(planSectionPreview(letters)).toEqual({
      kind: 'next',
      next: null,
      normalized: null,
    });
  });
});
