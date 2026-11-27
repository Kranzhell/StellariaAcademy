import { FormControl, FormGroup } from '@angular/forms';

import {
  ageRangeValidator,
  isDateWithinRange,
  isStrictDateOrder,
  maxFutureDateValidator,
  notFutureValidator,
} from './date.validators';

describe('date.validators', () => {
  it('rechaza fechas futuras en nacimiento', () => {
    const control = new FormControl('');
    const validator = notFutureValidator();
    control.setValue('2999-01-01');
    expect(validator(control)).toEqual({ dateFuture: true });
    control.setValue('2000-01-01');
    expect(validator(control)).toBeNull();
  });

  it('aplica 2–18 años a estudiantes y 18+ a empleados en la fecha de contratación', () => {
    const student = new FormControl('');
    const studentRule = ageRangeValidator(2, 18);
    student.setValue('2025-01-01');
    expect(studentRule(student)).toEqual({ ageTooYoung: true });
    student.setValue('2000-01-01');
    expect(studentRule(student)).toEqual({ ageTooOld: true });
    student.setValue('2015-01-01');
    expect(studentRule(student)).toBeNull();

    const group = new FormGroup({
      hired_on: new FormControl('2026-03-01'),
      birth_date: new FormControl('2010-01-01'),
    });
    const employeeRule = ageRangeValidator(18, 120, 'hired_on');
    expect(employeeRule(group.controls.birth_date)).toEqual({ ageTooYoung: true });
    group.controls.birth_date.setValue('1990-01-01');
    expect(employeeRule(group.controls.birth_date)).toBeNull();
  });

  it('bloquea fechas de ingreso/contratación más allá de un año', () => {
    const control = new FormControl('');
    const validator = maxFutureDateValidator();
    const soon = new Date();
    soon.setMonth(soon.getMonth() + 3);
    const iso = `${soon.getFullYear()}-${String(soon.getMonth() + 1).padStart(2, '0')}-01`;
    control.setValue(iso);
    expect(validator(control)).toBeNull();
    const far = new Date();
    far.setFullYear(far.getFullYear() + 3);
    control.setValue(`${far.getFullYear()}-01-01`);
    expect(validator(control)).toEqual({ dateTooFar: true });
  });

  it('exige orden estricto y contención en el año escolar', () => {
    expect(isStrictDateOrder('2026-09-01', '2026-09-01')).toBe(false);
    expect(isStrictDateOrder('2026-09-01', '2026-12-15')).toBe(true);
    expect(isDateWithinRange('2026-08-31', '2026-09-01', '2027-07-31')).toBe(false);
    expect(isDateWithinRange('2026-10-01', '2026-09-01', '2027-07-31')).toBe(true);
  });
});
