import { Directive, ElementRef, HostListener, Input, OnInit, inject } from '@angular/core';
import { NgControl } from '@angular/forms';

import { TextInputComponent } from '@shared/text-input/text-input.component';
import { applyFormatted } from './mask-utils';

/** Fuerza un entero (opcionalmente acotado) en el FormControl y en la vista. */
@Directive({
  selector: '[stlIntegerMask]',
  standalone: true,
})
export class IntegerMaskDirective implements OnInit {
  @Input() stlMin: number | null = null;
  @Input() stlMax: number | null = null;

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
      this.display(value === null || value === undefined ? '' : String(value));
    });
  }

  @HostListener('input', ['$event'])
  onInput(event: Event): void {
    const input = this.input;
    if (!input) return;
    const raw = (event.target as HTMLInputElement).value;
    const digits = raw.replace(/\D/g, '');
    let parsed = digits === '' ? null : Number.parseInt(digits, 10);
    if (parsed !== null) {
      if (this.stlMin !== null && parsed < this.stlMin) parsed = this.stlMin;
      if (this.stlMax !== null && parsed > this.stlMax) parsed = this.stlMax;
    }
    const formatted = parsed === null ? '' : String(parsed);
    applyFormatted(input, raw, formatted, input.selectionStart ?? raw.length, /\d/);
    this.textInput?.setDisplayValue(formatted);
    this.setValue(parsed);
  }

  private display(value: string): void {
    const input = this.input;
    if (!input || input.value === value) return;
    this.formatting = true;
    input.value = value;
    this.textInput?.setDisplayValue(value);
    this.formatting = false;
  }

  private setValue(parsed: number | null): void {
    if (!this.control?.control) return;
    this.formatting = true;
    this.control.control.setValue(parsed, { emitModelToViewChange: false });
    this.formatting = false;
  }
}
