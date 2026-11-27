import { FormControl, FormGroup } from '@angular/forms';

import {
  fieldError,
  integerValidator,
  matchPasswordValidator,
  timeOrderValidator,
  trimmedRequired,
  usernameValidator,
} from './form.validators';

describe('form.validators', () => {
  it('valida el alias con la misma regla que el backend', () => {
    const control = new FormControl('  Ada_1 ');
    expect(usernameValidator(control)).toBeNull();
    control.setValue('1ada');
    expect(usernameValidator(control)).toEqual({ usernameCharset: true });
    control.setValue('ab');
    expect(usernameValidator(control)).toEqual({ usernameLength: true });
  });

  it('comprueba la confirmación contra el campo indicado', () => {
    const group = new FormGroup({
      nextPassword: new FormControl('secreto123'),
      confirm: new FormControl('otro'),
    });
    const validator = matchPasswordValidator('nextPassword');
    expect(validator(group.controls.confirm)).toEqual({ passwordMismatch: true });
    group.controls.confirm.setValue('secreto123');
    expect(validator(group.controls.confirm)).toBeNull();
  });

  it('trimmedRequired rechaza espacios y da mensajes en español', () => {
    const control = new FormControl('   ');
    control.addValidators(trimmedRequired());
    control.updateValueAndValidity();
    expect(control.errors).toEqual({ required: true });
    control.markAsTouched();
    expect(fieldError(control)).toBe('Este campo es obligatorio.');
    control.setValue('Ada');
    expect(fieldError(control)).toBeNull();
  });

  it('valida enteros positivos y orden de horas', () => {
    expect(integerValidator(1, 999)(new FormControl(30))).toBeNull();
    expect(integerValidator(1, 999)(new FormControl(0))).toEqual({ integerRange: true });
    expect(integerValidator(1, 999)(new FormControl(1.5))).toEqual({ integerRange: true });

    const group = new FormGroup({
      starts_at: new FormControl('08:00'),
      ends_at: new FormControl('07:00'),
    });
    const validator = timeOrderValidator('starts_at');
    expect(validator(group.controls.ends_at)).toEqual({ timeOrder: true });
    group.controls.ends_at.setValue('09:00');
    expect(validator(group.controls.ends_at)).toBeNull();
  });
});
