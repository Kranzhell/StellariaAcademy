// =============================================================================
// Validadores de fecha compartidos (ADR-0024)
// =============================================================================
// Todas las fechas del contrato HTTP son ISO `YYYY-MM-DD`. Los validadores
// trabajan sobre cadenas y calculan edades con fecha de referencia opcional
// (por ejemplo, `hired_on` para empleados).
// =============================================================================

import { AbstractControl, ValidationErrors, ValidatorFn } from '@angular/forms';

/** Parsea un ISO estricto sin pasar por el constructor local de `Date`. */
export function parseIsoDate(value: unknown): Date | null {
  if (typeof value !== 'string' || !/^\d{4}-\d{2}-\d{2}$/.test(value)) return null;
  const [year, month, day] = value.split('-').map(Number);
  const date = new Date(year!, month! - 1, day!);
  if (
    date.getFullYear() !== year ||
    date.getMonth() !== month! - 1 ||
    date.getDate() !== day
  ) {
    return null;
  }
  return date;
}

/** Edad cumplida en `reference`; nunca negativa. */
export function ageOn(birth: Date, reference: Date): number {
  let age = reference.getFullYear() - birth.getFullYear();
  const monthDelta = reference.getMonth() - birth.getMonth();
  if (monthDelta < 0 || (monthDelta === 0 && reference.getDate() < birth.getDate())) {
    age -= 1;
  }
  return age;
}

/** `end` debe ser estrictamente posterior a `start`. */
export function isStrictDateOrder(start: string, end: string): boolean {
  const a = parseIsoDate(start);
  const b = parseIsoDate(end);
  return a !== null && b !== null && b > a;
}

/** La fecha debe estar dentro del rango `[start, end]` del año escolar. */
export function isDateWithinRange(date: string, start: string, end: string): boolean {
  const value = parseIsoDate(date);
  const from = parseIsoDate(start);
  const until = parseIsoDate(end);
  return value !== null && from !== null && until !== null && value >= from && value <= until;
}

/** Fecha nunca futura. */
export function notFutureValidator(): ValidatorFn {
  return (control: AbstractControl): ValidationErrors | null => {
    if (!control.value) return null;
    const date = parseIsoDate(control.value);
    if (date === null) return { dateFormat: true };
    const today = new Date();
    today.setHours(0, 0, 0, 0);
    return date > today ? { dateFuture: true } : null;
  };
}

/**
 * Rango de edad en años cumplidos. `referenceControlName` permite usar la
 * fecha de contratación/ingreso; si no existe o está vacía, se usa hoy.
 */
export function ageRangeValidator(
  minYears: number,
  maxYears: number,
  referenceControlName?: string,
): ValidatorFn {
  return (control: AbstractControl): ValidationErrors | null => {
    if (!control.value) return null;
    const birth = parseIsoDate(control.value);
    if (birth === null) return { dateFormat: true };
    const rawReference = referenceControlName
      ? control.parent?.get(referenceControlName)?.value
      : null;
    const reference = parseIsoDate(rawReference) ?? new Date();
    const age = ageOn(birth, reference);
    if (age < minYears) return { ageTooYoung: true };
    if (age > maxYears) return { ageTooOld: true };
    return null;
  };
}

/** La fecha no puede superar `hoy + monthsAhead` (por defecto, un año). */
export function maxFutureDateValidator(monthsAhead = 12): ValidatorFn {
  return (control: AbstractControl): ValidationErrors | null => {
    if (!control.value) return null;
    const date = parseIsoDate(control.value);
    if (date === null) return { dateFormat: true };
    const limit = new Date();
    limit.setMonth(limit.getMonth() + monthsAhead);
    limit.setHours(23, 59, 59, 999);
    return date > limit ? { dateTooFar: true } : null;
  };
}

/** Orden estricto entre el control `startName` y el control que se valida. */
export function dateOrderValidator(startName: string): ValidatorFn {
  return (control: AbstractControl): ValidationErrors | null => {
    if (!control.value) return null;
    const start = String(control.parent?.get(startName)?.value ?? '');
    if (!start) return null;
    return isStrictDateOrder(start, String(control.value)) ? null : { dateOrder: true };
  };
}
