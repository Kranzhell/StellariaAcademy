import { describe, expect, it } from 'vitest';

import {
  annualStatusTone,
  evaluationStatusTone,
  finalLetterTone,
  qualitativeGradeTone,
  quantitativeGradeTone,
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

  it('clasifica la nota cuantitativa con quant.pass / attention / fail', () => {
    expect(quantitativeGradeTone('18.00')).toContain('quant-pass');
    expect(quantitativeGradeTone('12.00')).toContain('quant-attention');
    expect(quantitativeGradeTone('08.00')).toContain('quant-fail');
  });

  it('reutiliza badges académicos para estados anuales', () => {
    expect(annualStatusTone('passed')).toContain('quant-pass');
    expect(annualStatusTone('in_remediation')).toContain('quant-attention');
    expect(annualStatusTone('failed')).toContain('quant-fail');
  });
});
