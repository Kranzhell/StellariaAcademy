/* Hallmark · macrostructure: Ecosystem Index · tone: warm-neutral · anchor hue: 270 (brand-purple) */
import { Component, Input, computed, forwardRef, signal } from '@angular/core';
import { ControlValueAccessor, FormsModule, NG_VALUE_ACCESSOR } from '@angular/forms';

// =============================================================================
// TextInputComponent
// =============================================================================
// Input de texto base reutilizable. Implementa ControlValueAccessor para
// enchufarlo en formularios reactivos via formControlName o [formControl].
// Cubre los estados visuales default / focus / error / disabled / required
// sin escribir CSS por componente consumidor. Etiqueta, helper text y a11y
// (aria-describedby, aria-invalid, label enlazado por for/id) automaticos.
//
// Los estados `invalid` y `touched` se aceptan como inputs desde el padre
// (que tiene acceso al FormControl). Esto evita el ciclo de inyeccion
// ControlValueAccessor <-> NgControl y mantiene el componente trivialmente
// testeable.
// =============================================================================

@Component({
  selector: 'stl-text-input',
  imports: [FormsModule],
  templateUrl: './text-input.component.html',
  styleUrl: './text-input.component.scss',
  providers: [
    {
      provide: NG_VALUE_ACCESSOR,
      useExisting: forwardRef(() => TextInputComponent),
      multi: true,
    },
  ],
})
export class TextInputComponent implements ControlValueAccessor {
  @Input() inputId = '';
  @Input() label = '';
  @Input() helperText = '';
  @Input() type: 'text' | 'email' | 'search' | 'tel' | 'url' = 'text';
  @Input() required = false;
  @Input() autocomplete = 'off';
  @Input() placeholder = '';
  @Input() minlength: number | null = null;
  @Input() maxlength: number | null = null;
  @Input() pattern: string | null = null;
  @Input() invalid = false;
  @Input() touched = false;

  protected readonly value = signal('');
  protected readonly disabled = signal(false);

  private onChange: (value: string) => void = () => {};
  private onTouched: () => void = () => {};

  protected readonly helperId = computed(() => `${this.inputId || 'stl'}-helper`);
  protected readonly showError = computed(() => this.invalid && this.touched);

  writeValue(value: string): void {
    this.value.set(value ?? '');
  }

  registerOnChange(fn: (value: string) => void): void {
    this.onChange = fn;
  }

  registerOnTouched(fn: () => void): void {
    this.onTouched = fn;
  }

  setDisabledState(isDisabled: boolean): void {
    this.disabled.set(isDisabled);
  }

  protected handleInput(event: Event): void {
    const target = event.target as HTMLInputElement;
    this.value.set(target.value);
    this.onChange(target.value);
  }

  protected handleBlur(): void {
    this.onTouched();
  }
}