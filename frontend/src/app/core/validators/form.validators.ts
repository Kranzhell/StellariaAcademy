import { AbstractControl, ValidationErrors, ValidatorFn } from '@angular/forms';

/** Regla canónica de `users.username`, espejo de `validate_username` en Rust. */
export function usernameValidator(control: AbstractControl): ValidationErrors | null {
  const value = String(control.value ?? '').trim().toLowerCase();
  if (value.length < 3 || value.length > 32) return { usernameLength: true };
  if (!/^[a-z][a-z0-9._]*$/.test(value)) return { usernameCharset: true };
  if (value.includes('..') || value.endsWith('.')) return { usernameDots: true };
  return null;
}

/** Confirmación de contraseña contra el campo indicado. */
export function matchPasswordValidator(passwordField: string): ValidatorFn {
  return (control: AbstractControl): ValidationErrors | null => {
    const password = control.parent?.get(passwordField)?.value;
    if (!control.value || !password) return null;
    return password === control.value ? null : { passwordMismatch: true };
  };
}

/** `Validators.required` que también rechaza cadenas solo con espacios. */
export function trimmedRequired(): ValidatorFn {
  return (control: AbstractControl): ValidationErrors | null =>
    typeof control.value === 'string' && control.value.trim().length === 0
      ? { required: true }
      : null;
}

/** Entero dentro de un rango, para capacidades y cantidades. */
export function integerValidator(min: number, max: number): ValidatorFn {
  return (control: AbstractControl): ValidationErrors | null => {
    if (control.value === null || control.value === '' || control.value === undefined) return null;
    const value = typeof control.value === 'number' ? control.value : Number(control.value);
    if (!Number.isInteger(value) || value < min || value > max) {
      return { integerRange: true };
    }
    return null;
  };
}

/** Teléfono venezolano: 7–15 dígitos, separadores `-`/`.`/espacio y `+` inicial. */
export function phoneValidator(): ValidatorFn {
  return (control: AbstractControl): ValidationErrors | null => {
    const value = String(control.value ?? '').trim();
    if (!value) return null;
    const valid = /^\+?[\d\s.-]+$/.test(value) && /\d{7,15}/.test(value.replace(/\D/g, ''));
    return valid ? null : { phoneFormat: true };
  };
}

/** `ends_at` debe ser estrictamente posterior a `starts_at` (`HH:MM`). */
export function timeOrderValidator(startField: string): ValidatorFn {
  return (control: AbstractControl): ValidationErrors | null => {
    if (!control.value) return null;
    const start = String(control.parent?.get(startField)?.value ?? '');
    if (!start) return null;
    return start < String(control.value) ? null : { timeOrder: true };
  };
}

/** Primer mensaje en español para los errores más habituales de los campos. */
export function fieldError(
  control: AbstractControl | null | undefined,
  labels: { required?: string; email?: string } = {},
): string | null {
  if (!control || !(control.touched || control.dirty) || !control.invalid) return null;
  if (control.hasError('required')) return labels.required ?? 'Este campo es obligatorio.';
  if (control.hasError('email')) return labels.email ?? 'Escribe un correo electrónico válido.';
  if (control.hasError('usernameLength')) return 'El alias debe tener entre 3 y 32 caracteres.';
  if (control.hasError('usernameCharset'))
    return 'El alias empieza con una letra y solo admite letras, números, punto y guion bajo.';
  if (control.hasError('usernameDots')) return 'El alias no admite puntos consecutivos ni finales.';
  if (control.hasError('passwordMismatch')) return 'Las contraseñas no coinciden.';
  if (control.hasError('integerRange')) return 'Escribe un número entero dentro del rango permitido.';
  if (control.hasError('timeOrder')) return 'La hora de fin debe ser posterior a la de inicio.';
  if (control.hasError('dateFuture')) return 'La fecha no puede ser futura.';
  if (control.hasError('ageTooYoung')) return 'La edad es menor al mínimo permitido.';
  if (control.hasError('ageTooOld')) return 'La edad supera el máximo permitido.';
  if (control.hasError('dateTooFar')) return 'La fecha no puede estar a más de un año en el futuro.';
  if (control.hasError('dateOrder')) return 'La fecha de fin debe ser posterior a la de inicio.';
  if (control.hasError('phoneFormat')) return 'Escribe un teléfono válido (ej. 0414-123.1234).';
  if (control.hasError('documentFormat')) return 'El documento no tiene el formato esperado.';
  return 'Revisa este campo.';
}
