import { Component, Input, computed, forwardRef, signal } from '@angular/core';
import { ControlValueAccessor, NG_VALUE_ACCESSOR } from '@angular/forms';

// =============================================================================
// SelectComponent
// =============================================================================
// Select base reutilizable. Implementa ControlValueAccessor para enchufarlo
// en formularios reactivos via formControlName o [formControl]. Misma API
// que <stl-text-input> para consistencia (label, helperText, required,
// invalid, touched explicitos — sin inyeccion de NgControl, que rompe la
// composicion).
//
// Las opciones se reciben como `{ value: string; label: string }[]`. Si el
// consumidor no pasa `placeholder`, se renderiza una opción vacía
// deshabilitada por defecto ("Selecciona una opción…") para que el <select>
// nativo nunca muestre visualmente la primera opción mientras el FormControl
// subyacente sigue en ''. Si las opciones ya incluyen una opción con
// `value: ''` (p. ej. "Sin asignar" o "Todos los lapsos"), esa opción manda y
// no se agrega el placeholder por defecto.
// =============================================================================

export interface SelectOption {
  readonly value: string;
  readonly label: string;
  /** Etapa/categoría opcional. Opciones consecutivas del mismo grupo se
   *  renderizan juntas dentro de un `<optgroup>`. */
  readonly group?: string;
  /** Deshabilita una opción concreta (p. ej. un curso sin cupo). */
  readonly disabled?: boolean;
}

interface SelectGroup {
  readonly label: string | null;
  readonly options: SelectOption[];
}

@Component({
  selector: 'stl-select',
  imports: [],
  templateUrl: './select.component.html',
  styleUrl: './select.component.scss',
  providers: [
    {
      provide: NG_VALUE_ACCESSOR,
      useExisting: forwardRef(() => SelectComponent),
      multi: true,
    },
  ],
})
export class SelectComponent implements ControlValueAccessor {
  @Input() inputId = '';
  @Input() label = '';
  @Input() helperText = '';
  @Input() placeholder = '';
  /** Oculta el placeholder vacío cuando el control ya trae un valor inicial. */
  @Input() hideEmptyOption = false;
  @Input() required = false;
  @Input() options: readonly SelectOption[] = [];
  @Input() invalid = false;
  @Input() touched = false;

  protected readonly value = signal('');
  protected readonly disabled = signal(false);

  private onChange: (value: string) => void = () => {};
  private onTouched: () => void = () => {};

  protected readonly helperId = computed(() => `${this.inputId || 'stl'}-helper`);

  /** Método (no computed): `invalid`/`touched` son inputs planos y cambian
   *  durante la vida del componente; un computed quedaría cacheado. */
  protected showError(): boolean {
    return this.invalid && this.touched;
  }

  writeValue(value: string | null): void {
    this.value.set(value ?? '');
  }

  /** Evita duplicar la opción vacía cuando las opciones ya la incluyen. */
  protected hasEmptyOption(): boolean {
    return this.options.some((option) => option.value === '');
  }

  /** Método (no computed): `options` es un input plano, no una signal. */
  protected groupedOptions(): SelectGroup[] | null {
    if (!this.options.some((option) => option.group)) return null;
    const groups: SelectGroup[] = [];
    for (const option of this.options) {
      const label = option.group || null;
      const last = groups[groups.length - 1];
      if (last && last.label === label) {
        last.options.push(option);
      } else {
        groups.push({ label, options: [option] });
      }
    }
    return groups;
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

  protected handleChange(event: Event): void {
    const target = event.target as HTMLSelectElement;
    this.value.set(target.value);
    this.onChange(target.value);
  }

  protected handleBlur(): void {
    this.onTouched();
  }
}
