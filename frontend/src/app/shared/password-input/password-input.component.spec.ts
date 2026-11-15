import { Component, signal } from '@angular/core';
import { ComponentFixture, TestBed } from '@angular/core/testing';
import { FormControl, ReactiveFormsModule } from '@angular/forms';
import { By } from '@angular/platform-browser';

import { PasswordInputComponent } from './password-input.component';

@Component({
  imports: [ReactiveFormsModule, PasswordInputComponent],
  template: `
    <stl-password-input
      inputId="password"
      [invalid]="invalid()"
      [touched]="touched()"
      describedBy="password-error"
      [formControl]="control" />
  `,
})
class TestHostComponent {
  invalid = signal(false);
  touched = signal(false);
  control = new FormControl('', { nonNullable: true });
}

describe('PasswordInputComponent', () => {
  let fixture: ComponentFixture<TestHostComponent>;
  let input: HTMLInputElement;

  beforeEach(async () => {
    await TestBed.configureTestingModule({ imports: [PasswordInputComponent] }).compileComponents();
    fixture = TestBed.createComponent(TestHostComponent);
    fixture.detectChanges();
    input = fixture.debugElement.query(By.css('input')).nativeElement as HTMLInputElement;
  });

  it('propagates aria-invalid and aria-describedby to the native input', () => {
    expect(input.getAttribute('aria-invalid')).toBe('false');
    expect(input.getAttribute('aria-describedby')).toBe('password-error');

    fixture.componentInstance.invalid.set(true);
    fixture.componentInstance.touched.set(true);
    fixture.detectChanges();

    expect(input.getAttribute('aria-invalid')).toBe('true');
  });

  it('toggles password visibility without losing the value', () => {
    fixture.componentInstance.control.setValue('secreto');
    fixture.detectChanges();
    expect(input.type).toBe('password');

    fixture.debugElement
      .query(By.css('button[aria-label="Mostrar contraseña"]'))
      .nativeElement.click();
    fixture.detectChanges();

    expect(input.type).toBe('text');
    expect(input.value).toBe('secreto');
  });
});
