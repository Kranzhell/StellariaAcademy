// =============================================================================
// Alcance de materias en la UI
// =============================================================================
// El backend compone el `code` interno (`MNE.PRE`, `MNE.PRI`) a partir de las
// etapas que elige el formulario y devuelve `scope` derivado en las respuestas.
// La UI ya no escribe códigos ni mnemónicos: solo marca Preescolar/Primaria y
// muestra el código resultante como dato de solo lectura. Este helper decide si
// una materia aplica al nivel de un curso (las materias legacy conservan `scope`
// con años de Bachillerato).
// =============================================================================

import { AcademicStage, SubjectResponse } from '@features/enrollment/enrollment.types';

/** Estado editable del alcance de una materia. */
export interface SubjectScopeDraft {
  readonly preschool: boolean;
  readonly primary: boolean;
}

export const DEFAULT_SCOPE_DRAFT: SubjectScopeDraft = {
  preschool: false,
  primary: true,
};

/** Precarga el formulario de alcance desde una materia existente. */
export function draftFromSubject(subject: SubjectResponse): SubjectScopeDraft {
  return {
    preschool: subject.scope.preschool,
    primary: subject.scope.primary,
  };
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
