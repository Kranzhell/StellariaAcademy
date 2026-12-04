import { Component, Input, computed, forwardRef, signal } from '@angular/core';
import { ControlValueAccessor, NG_VALUE_ACCESSOR } from '@angular/forms';


export interface SelectOption {
  readonly value: string;
  readonly label: string;
  readonly group?: string;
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
