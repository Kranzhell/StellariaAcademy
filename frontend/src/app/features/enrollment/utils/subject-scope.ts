// =============================================================================
// Alcance de materias en la UI
// =============================================================================
// El backend codifica el alcance en `subjects.code` con sufijos estructurados
// (`PRE`, `PRI`) y devuelve `scope` derivado. Etapa 6: Bachillerato está
// apagado, así que el formulario solo ofrece Preescolar y Primaria. Editar una
// materia legacy con sufijos `BAC*` normaliza su código a `PRE`/`PRI` (o global
// si no queda ninguna etapa marcada). Este helper arma el código desde el
// formulario, precarga el formulario desde `scope` y decide si una materia
// aplica al nivel de un curso (las materias legacy conservan `scope` con años).
// =============================================================================

import { AcademicStage, SubjectResponse } from '@features/enrollment/enrollment.types';

/** Estado editable del alcance de una materia. */
export interface SubjectScopeDraft {
  readonly mnemonic: string;
  readonly preschool: boolean;
  readonly primary: boolean;
}

export const DEFAULT_SCOPE_DRAFT: SubjectScopeDraft = {
  mnemonic: '',
  preschool: false,
  primary: false,
};

/** Precarga el formulario de alcance desde una materia existente. */
export function draftFromSubject(subject: SubjectResponse): SubjectScopeDraft {
  const mnemonic = (subject.code ?? '').split('.')[0] ?? '';
  return {
    mnemonic,
    preschool: subject.scope.preschool,
    primary: subject.scope.primary,
  };
}

/** Indica si el borrador declara alguna etapa (requiere mnemónico). */
export function draftHasScope(draft: SubjectScopeDraft): boolean {
  return draft.preschool || draft.primary;
}

/**
 * Compone el `code` estructurado: `LEN.PRE.PRI`, `MAT.PRI`, `CNA.PRE`.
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
