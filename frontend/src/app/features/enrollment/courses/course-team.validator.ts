import { AbstractControl, ValidationErrors, ValidatorFn } from '@angular/forms';

/** Clave de error compartida por los formularios de creación y edición de curso. */
export const DUPLICATE_TEAM_ERROR = 'duplicateTeacher';

/** Texto único para el aviso de cargos repetidos del equipo de aula. */
export const DUPLICATE_TEAM_MESSAGE = 'Un docente no puede ocupar más de un cargo en el curso.';

/**
 * Valida que guía, auxiliar y suplente sean docentes distintos.
 *
 * Los valores vacíos («Sin asignar») se ignoran. Es un validador de grupo
 * porque la regla cruza tres controles hermanos; el backend la misma
 * invariante en el servicio con `teacher_already_assigned_in_year`.
 */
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
