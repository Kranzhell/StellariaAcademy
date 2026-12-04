import { Component, Input, computed, forwardRef, signal } from '@angular/core';
import { ControlValueAccessor, FormsModule, NG_VALUE_ACCESSOR } from '@angular/forms';

import { IconComponent } from '@shared/icon/icon.component';


@Component({
  selector: 'stl-password-input',
  imports: [FormsModule, IconComponent],
  templateUrl: './password-input.component.html',
  styleUrl: './password-input.component.scss',
  providers: [
    {
      provide: NG_VALUE_ACCESSOR,
      useExisting: forwardRef(() => PasswordInputComponent),
      multi: true,
    },
  ],
})
export class PasswordInputComponent implements ControlValueAccessor {
  @Input() inputId = '';
  @Input() autocomplete: 'current-password' | 'new-password' | 'off' = 'current-password';
  @Input() placeholder = '';
  @Input() minlength: number | null = null;
  @Input() maxlength: number | null = null;
  @Input() required = false;
  @Input() invalid = false;
  @Input() touched = false;
  @Input() describedBy = '';

  protected readonly revealed = signal(false);
  protected showError(): boolean {
    return this.invalid && this.touched;
  }
  protected value = '';


  private onChange: (value: string) => void = () => {};
  private onTouched: () => void = () => {};

  writeValue(value: string): void {
    this.value = value ?? '';
  }

  registerOnChange(fn: (value: string) => void): void {
    this.onChange = fn;
  }

  registerOnTouched(fn: () => void): void {
    this.onTouched = fn;
  }

  setDisabledState(isDisabled: boolean): void {
    this.disabled = isDisabled;
  }

  protected disabled = false;

  protected handleInput(event: Event): void {
    const target = event.target as HTMLInputElement;
    this.value = target.value;
    this.onChange(this.value);
  }

  protected handleBlur(): void {
    this.onTouched();
  }

  protected toggleRevealed(): void {
    this.revealed.update((v) => !v);
  }
}