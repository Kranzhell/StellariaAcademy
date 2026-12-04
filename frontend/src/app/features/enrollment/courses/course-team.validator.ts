import { AbstractControl, ValidationErrors, ValidatorFn } from '@angular/forms';

export const DUPLICATE_TEAM_ERROR = 'duplicateTeacher';

export const DUPLICATE_TEAM_MESSAGE = 'Un docente no puede ocupar más de un cargo en el curso.';

export function distinctCourseTeamValidator(): ValidatorFn {
  return (control: AbstractControl): ValidationErrors | null => {
    const ids = [
      control.get('homeroom_teacher_id')?.value,
      control.get('assistant_teacher_id')?.value,
      control.get('substitute_teacher_id')?.value,
    ]
      .map((value) => String(value ?? '').trim())
      .filter((value) => value.length > 0);

    return new Set(ids).size === ids.length ? null : { [DUPLICATE_TEAM_ERROR]: true };
  };
}
