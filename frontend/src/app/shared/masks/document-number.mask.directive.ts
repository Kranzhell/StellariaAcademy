import { Directive, ElementRef, HostListener, Input, OnChanges, OnInit, inject } from '@angular/core';
import { NgControl } from '@angular/forms';

import { TextInputComponent } from '@shared/text-input/text-input.component';
import { applyFormatted, caretAfterFormat, formatThousands } from './mask-utils';

/**
 * Formatea `document_number` sin alterar su valor canónico (ADR-0024):
 *   - V/E: el FormControl guarda solo dígitos; la vista agrupa de 3 en 3.
 *   - P: el FormControl guarda mayúsculas alfanuméricas; la vista es idéntica.
 *
 * Se aplica sobre `<stl-text-input>` y actúa sobre su `<input>` interno.
 */
@Directive({
  selector: '[stlDocumentMask]',
  standalone: true,
})
export class DocumentNumberMaskDirective implements OnInit, OnChanges {
  @Input() stlDocumentType = 'V';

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

  ngOnChanges(): void {
    this.display(String(this.control?.control?.value ?? ''));
  }

  @HostListener('input', ['$event'])
  onInput(event: Event): void {
    const input = this.input;
    if (!input) return;
    const raw = (event.target as HTMLInputElement).value;
    const caret = input.selectionStart ?? raw.length;
    const canonical = this.canonicalize(raw);
    const formatted = this.format(canonical);
    applyFormatted(input, raw, formatted, caret, /\d/);
    this.textInput?.setDisplayValue(formatted);
    this.setValue(canonical);
  }

  private canonicalize(raw: string): string {
    return this.stlDocumentType === 'P'
      ? raw.trim().toUpperCase().replace(/[^A-Z0-9\s-]/g, '')
      : raw.replace(/\D/g, '');
  }

  private format(canonical: string): string {
    return this.stlDocumentType === 'P' ? canonical : formatThousands(canonical);
  }

  private display(value: string): void {
    const input = this.input;
    if (!input) return;
    const formatted = this.format(this.canonicalize(value));
    if (input.value === formatted) return;
    this.formatting = true;
    input.value = formatted;
    this.textInput?.setDisplayValue(formatted);
    input.setSelectionRange(
      caretAfterFormat(value, formatted, value.length, /\d/),
      caretAfterFormat(value, formatted, value.length, /\d/),
    );
    this.formatting = false;
  }

  private setValue(canonical: string): void {
    if (!this.control?.control) return;
    this.formatting = true;
    this.control.control.setValue(canonical, { emitModelToViewChange: false });
    this.formatting = false;
  }
}
