/* Hallmark · macrostructure: Ecosystem Index · tone: warm-neutral · anchor hue: 270 (brand-purple) */
import { Component, ElementRef, Input, ViewChild, computed, forwardRef, signal } from '@angular/core';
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
// Con `type="number"` el CVA emite `number | null` (vacío o inválido → null)
// para que los FormControl numéricos del backend no reciban strings.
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
  @Input() type: 'text' | 'email' | 'search' | 'tel' | 'url' | 'number' | 'time' = 'text';
  @Input() required = false;
  @Input() autocomplete = 'off';
  @Input() placeholder = '';
  @Input() minlength: number | null = null;
  @Input() maxlength: number | null = null;
  @Input() pattern: string | null = null;
  @Input() invalid = false;
  @Input() touched = false;

  @ViewChild('input', { static: true })
  private inputRef!: ElementRef<HTMLInputElement>;

  /** Hook limpio para directivas de formato que operan sobre el `<input>` real. */
  get nativeInput(): HTMLInputElement {
    return this.inputRef.nativeElement;
  }

  protected readonly value = signal<string | number | null>('');
  protected readonly disabled = signal(false);

  private onChange: (value: string | number | null) => void = () => {};
  private onTouched: () => void = () => {};

  protected readonly helperId = computed(() => `${this.inputId || 'stl'}-helper`);

  /** Método (no computed): `invalid`/`touched` son inputs planos y cambian
   *  durante la vida del componente; un computed quedaría cacheado. */
  protected showError(): boolean {
    return this.invalid && this.touched;
  }

  writeValue(value: string | number | null): void {
    this.value.set(value ?? '');
  }

  /** Permite a una directiva de máscara mantener el texto formateado en pantalla. */
  setDisplayValue(value: string): void {
    this.value.set(value);
  }

  registerOnChange(fn: (value: string | number | null) => void): void {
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
    if (this.type === 'number') {
      const parsed = target.valueAsNumber;
      const next = Number.isNaN(parsed) ? null : parsed;
      this.value.set(next);
      this.onChange(next);
      return;
    }
    this.value.set(target.value);
    this.onChange(target.value);
  }

  protected handleBlur(): void {
    this.onTouched();
  }
}