
import { SubjectResponse } from '@features/enrollment/enrollment.types';

export interface SubjectStageDraft {
  readonly applies_to_preschool: boolean;
  readonly applies_to_primary: boolean;
}

export const DEFAULT_SUBJECT_STAGES: SubjectStageDraft = {
  applies_to_preschool: false,
  applies_to_primary: true,
};

export function draftFromSubject(subject: SubjectResponse): SubjectStageDraft {
  return {
    applies_to_preschool: subject.applies_to_preschool,
    applies_to_primary: subject.applies_to_primary,
  };
}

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

