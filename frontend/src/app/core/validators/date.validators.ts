
import { AbstractControl, ValidationErrors, ValidatorFn } from '@angular/forms';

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

export function ageOn(birth: Date, reference: Date): number {
  let age = reference.getFullYear() - birth.getFullYear();
  const monthDelta = reference.getMonth() - birth.getMonth();
  if (monthDelta < 0 || (monthDelta === 0 && reference.getDate() < birth.getDate())) {
    age -= 1;
  }
  return age;
}

export function isStrictDateOrder(start: string, end: string): boolean {
  const a = parseIsoDate(start);
  const b = parseIsoDate(end);
  return a !== null && b !== null && b > a;
}

export function isDateWithinRange(date: string, start: string, end: string): boolean {
  const value = parseIsoDate(date);
  const from = parseIsoDate(start);
  const until = parseIsoDate(end);
  return value !== null && from !== null && until !== null && value >= from && value <= until;
}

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

export function dateOrderValidator(startName: string): ValidatorFn {
  return (control: AbstractControl): ValidationErrors | null => {
    if (!control.value) return null;
    const start = String(control.parent?.get(startName)?.value ?? '');
    if (!start) return null;
    return isStrictDateOrder(start, String(control.value)) ? null : { dateOrder: true };
  };
}
