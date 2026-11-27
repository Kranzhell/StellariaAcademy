import { Directive, ElementRef, HostListener, OnInit, inject } from '@angular/core';
import { NgControl } from '@angular/forms';

import { TextInputComponent } from '@shared/text-input/text-input.component';
import { applyFormatted, caretAfterFormat } from './mask-utils';

/** `04141231234` → `0414-123.1234`; `+584141231234` → `+58 414-123.1234`. */
export function formatPhone(raw: string): string {
  const hasPlus = raw.trimStart().startsWith('+');
  const digits = raw.replace(/\D/g, '').slice(0, hasPlus ? 12 : 11);
  if (hasPlus) {
    const country = digits.slice(0, 2);
    const rest = digits.slice(2);
    let out = `+${country}`;
    if (rest.length > 0) out += ` ${rest.slice(0, 3)}`;
    if (rest.length > 3) out += `-${rest.slice(3, 6)}`;
    if (rest.length > 6) out += `.${rest.slice(6, 10)}`;
    return out;
  }
  const local = digits.slice(0, 11);
  let out = local.slice(0, 4);
  if (local.length > 4) out += `-${local.slice(4, 7)}`;
  if (local.length > 7) out += `.${local.slice(7, 11)}`;
  return out;
}

/**
 * Bloquea letras y formatea el teléfono venezolano en pantalla. El valor del
 * FormControl es el texto formateado: el backend guarda `trim` y admite `-`,
 * `.` y espacio por compatibilidad (ADR-0024).
 */
@Directive({
  selector: '[stlPhoneMask]',
})
export class PhoneMaskDirective implements OnInit {
  private readonly host = inject(ElementRef<HTMLElement>);
  private readonly control = inject(NgControl, { optional: true });
  private readonly textInput = inject(TextInputComponent, { optional: true });
  private formatting = false;

  private get input(): HTMLInputElement | null {
    if (this.textInput?.nativeInput) return this.textInput.nativeInput;
    const element = this.host.nativeElement;
    return element instanceof HTMLInputElement
      ? element
      : (element.querySelector('input') as HTMLInputElement | null);
  }

  ngOnInit(): void {
    this.control?.control?.valueChanges.subscribe((value) => {
      if (this.formatting) return;
      this.display(String(value ?? ''));
    });
    this.display(String(this.control?.control?.value ?? ''));
  }

  @HostListener('input', ['$event'])
  onInput(event: Event): void {
    const input = this.input;
    if (!input) return;
    const raw = (event.target as HTMLInputElement).value;
    const caret = input.selectionStart ?? raw.length;
    const formatted = formatPhone(raw);
    applyFormatted(input, raw, formatted, caret, /\d/);
    this.textInput?.setDisplayValue(formatted);
    this.setValue(formatted);
  }

  private display(value: string): void {
    const input = this.input;
    if (!input) return;
    const formatted = formatPhone(value);
    if (input.value === formatted) return;
    this.formatting = true;
    input.value = formatted;
    this.textInput?.setDisplayValue(formatted);
    input.setSelectionRange(formatted.length, formatted.length);
    this.formatting = false;
  }

  private setValue(formatted: string): void {
    if (!this.control?.control) return;
    this.formatting = true;
    this.control.control.setValue(formatted, { emitModelToViewChange: false });
    this.formatting = false;
  }
}
