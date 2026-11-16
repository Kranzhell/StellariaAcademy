// =============================================================================
// Etapas de una materia en la UI
// =============================================================================
// El backend persiste `applies_to_preschool` / `applies_to_primary` en
// columnas. La UI solo marca las etapas y muestra una etiqueta derivada; ya no
// escribe códigos ni interpreta sufijos `.PRE`/`.PRI`.

import { SubjectResponse } from '@features/enrollment/enrollment.types';

/** Estado editable de las etapas de una materia. */
export interface SubjectStageDraft {
  readonly applies_to_preschool: boolean;
  readonly applies_to_primary: boolean;
}

export const DEFAULT_SUBJECT_STAGES: SubjectStageDraft = {
  applies_to_preschool: false,
  applies_to_primary: true,
};

/** Precarga el formulario de etapas desde una materia existente. */
export function draftFromSubject(subject: SubjectResponse): SubjectStageDraft {
  return {
    applies_to_preschool: subject.applies_to_preschool,
    applies_to_primary: subject.applies_to_primary,
  };
}

/** Etiqueta corta en español para chips y agrupaciones. */
export function subjectStageLabel(subject: SubjectResponse): string {
  if (subject.applies_to_preschool && subject.applies_to_primary) {
    return 'Preescolar · Primaria';
  }
  if (subject.applies_to_preschool) {
    return 'Preescolar';
  }
  if (subject.applies_to_primary) {
    return 'Primaria';
  }
  return 'Sin etapa';
}

/** Indica si la materia aplica a la etapa de un curso. */
export function subjectAppliesToStage(
  subject: Pick<SubjectResponse, 'applies_to_preschool' | 'applies_to_primary'>,
  stage: string,
): boolean {
  if (stage === 'preschool') {
    return subject.applies_to_preschool;
  }
  if (stage === 'primary') {
    return subject.applies_to_primary;
  }
  return false;
}
