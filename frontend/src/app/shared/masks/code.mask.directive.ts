import { Directive, ElementRef, HostListener, OnInit, inject } from '@angular/core';
import { NgControl } from '@angular/forms';

import { TextInputComponent } from '@shared/text-input/text-input.component';
import { applyFormatted } from './mask-utils';

/** Normaliza RIF y códigos DEA: mayúsculas, letras, dígitos y guiones. */
@Directive({
  selector: '[stlCodeMask]',
  standalone: true,
})
export class CodeMaskDirective implements OnInit {
  private readonly host = inject(ElementRef<HTMLElement>);
  private readonly control = inject(NgControl, { optional: true });
  private readonly textInput = inject(TextInputComponent, { optional: true });

  private get input(): HTMLInputElement | null {
    if (this.textInput?.nativeInput) return this.textInput.nativeInput;
    const element = this.host.nativeElement;
    return element instanceof HTMLInputElement
      ? element
      : (element.querySelector('input') as HTMLInputElement | null);
  }

  ngOnInit(): void {
    this.display(String(this.control?.control?.value ?? ''));
  }

  @HostListener('input', ['$event'])
  onInput(event: Event): void {
    const input = this.input;
    if (!input) return;
    const raw = (event.target as HTMLInputElement).value;
    const formatted = raw.toUpperCase().replace(/[^A-Z0-9-]/g, '');
    applyFormatted(input, raw, formatted, input.selectionStart ?? raw.length, /[A-Z0-9]/);
    this.textInput?.setDisplayValue(formatted);
    this.control?.control?.setValue(formatted, { emitModelToViewChange: false });
  }

  private display(value: string): void {
    const input = this.input;
    if (!input) return;
    const formatted = value.toUpperCase().replace(/[^A-Z0-9-]/g, '');
    if (input.value === formatted) return;
    input.value = formatted;
    this.textInput?.setDisplayValue(formatted);
  }
}
