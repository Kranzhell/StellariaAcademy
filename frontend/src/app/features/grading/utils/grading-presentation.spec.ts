import { describe, expect, it } from 'vitest';

import {
  annualStatusTone,
  evaluationStatusTone,
  finalLetterTone,
  qualitativeGradeTone,
} from './grading-presentation';

describe('grading-presentation — badges del DS', () => {
  it('usa los 4 tonos EBRA en orden E → B → R → A', () => {
    expect(qualitativeGradeTone('E')).toBe('stl-badge stl-badge--grade-excelente');
    expect(qualitativeGradeTone('B')).toBe('stl-badge stl-badge--grade-bien');
    expect(qualitativeGradeTone('R')).toBe('stl-badge stl-badge--grade-regular');
    expect(qualitativeGradeTone('A')).toBe('stl-badge stl-badge--grade-aceptable');
  });

  it('diferencia Borrador de Cerrada', () => {
    expect(evaluationStatusTone('draft')).toContain('stl-badge--status-draft');
    expect(evaluationStatusTone('closed')).toContain('stl-badge--status-closed');
    expect(evaluationStatusTone('draft')).not.toBe(evaluationStatusTone('closed'));
  });

  it('usa final.A..E para el literal anual', () => {
    expect(finalLetterTone('A')).toContain('final-a');
    expect(finalLetterTone('E')).toContain('final-e');
  });

  it('reutiliza badges académicos para estados anuales', () => {
    expect(annualStatusTone('promoted')).toContain('quant-pass');
    expect(annualStatusTone('passed')).toContain('quant-pass');
    expect(annualStatusTone('failed')).toContain('quant-fail');
  });
});
