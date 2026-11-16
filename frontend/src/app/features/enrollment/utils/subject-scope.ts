// =============================================================================
// Alcance de materias en la UI
// =============================================================================
// El backend codifica el alcance en `subjects.code` con sufijos estructurados
// (`PRE`, `PRI`, `BAC`, `BAC{n}`, `BAC{n}-{m}`) y devuelve `scope` derivado.
// Este helper arma el código desde el formulario, precarga el formulario desde
// `scope` y decide si una materia aplica al nivel de un curso.
// =============================================================================

import { AcademicStage, SubjectResponse } from '@features/enrollment/enrollment.types';

/** Estado editable del alcance de una materia. */
export interface SubjectScopeDraft {
  readonly mnemonic: string;
  readonly preschool: boolean;
  readonly primary: boolean;
  readonly highSchool: boolean;
  readonly highSchoolFrom: number;
  readonly highSchoolTo: number;
}

export const DEFAULT_SCOPE_DRAFT: SubjectScopeDraft = {
  mnemonic: '',
  preschool: false,
  primary: false,
  highSchool: false,
  highSchoolFrom: 1,
  highSchoolTo: 5,
};

/** Precarga el formulario de alcance desde una materia existente. */
export function draftFromSubject(subject: SubjectResponse): SubjectScopeDraft {
  const mnemonic = (subject.code ?? '').split('.')[0] ?? '';
  const years = subject.scope.high_school_years;
  return {
    mnemonic,
    preschool: subject.scope.preschool,
    primary: subject.scope.primary,
    highSchool: years !== null,
    highSchoolFrom: years?.from ?? 1,
    highSchoolTo: years?.to ?? 5,
  };
}

/** Indica si el borrador declara alguna etapa (requiere mnemónico). */
export function draftHasScope(draft: SubjectScopeDraft): boolean {
  return draft.preschool || draft.primary || draft.highSchool;
}

/**
 * Compone el `code` estructurado: `MAT.PRI.BAC`, `FIS.BAC3`, `LEN.PRE.PRI`.
 * Sin etapas devuelve solo el mnemónico (o cadena vacía).
 */
export function composeSubjectCode(draft: SubjectScopeDraft): string {
  const mnemonic = draft.mnemonic.trim().toUpperCase();
  const scopes: string[] = [];
  if (draft.preschool) {
    scopes.push('PRE');
  }
  if (draft.primary) {
    scopes.push('PRI');
  }
  if (draft.highSchool) {
    const from = clampYear(draft.highSchoolFrom);
    const to = clampYear(draft.highSchoolTo);
    const min = Math.min(from, to);
    const max = Math.max(from, to);
    if (min === 1 && max === 5) {
      scopes.push('BAC');
    } else if (min === max) {
      scopes.push(`BAC${min}`);
    } else {
      scopes.push(`BAC${min}-${max}`);
    }
  }
  return [mnemonic, ...scopes].filter((part) => part.length > 0).join('.');
}

/** Indica si la materia aplica a un nivel concreto del curso. */
export function matchesCourseLevel(
  scope: SubjectResponse['scope'],
  stage: AcademicStage | string,
  levelNumber: number,
): boolean {
  if (scope.kind === 'global') {
    return true;
  }
  if (stage === 'preschool') {
    return scope.preschool;
  }
  if (stage === 'primary') {
    return scope.primary;
  }
  const years = scope.high_school_years;
  return years !== null && levelNumber >= years.from && levelNumber <= years.to;
}

function clampYear(year: number): number {
  if (!Number.isFinite(year)) {
    return 1;
  }
  return Math.min(5, Math.max(1, Math.trunc(year)));
}
