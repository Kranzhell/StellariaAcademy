import { Component, signal } from '@angular/core';
import { ComponentFixture, TestBed } from '@angular/core/testing';
import { FormControl, ReactiveFormsModule } from '@angular/forms';
import { By } from '@angular/platform-browser';

import { TextInputComponent } from '@shared/text-input/text-input.component';
import { DocumentNumberMaskDirective } from './document-number.mask.directive';
import { caretAfterFormat } from './mask-utils';

@Component({
  imports: [ReactiveFormsModule, TextInputComponent, DocumentNumberMaskDirective],
  template: `
    <stl-text-input [formControl]="doc" stlDocumentMask [stlDocumentType]="docType()" />
  `,
})
class HostComponent {
  docType = signal('V');
  doc = new FormControl('', { nonNullable: true });
}

describe('DocumentNumberMaskDirective', () => {
  let fixture: ComponentFixture<HostComponent>;
  let host: HostComponent;
  let input: HTMLInputElement;

  beforeEach(async () => {
    await TestBed.configureTestingModule({ imports: [HostComponent] }).compileComponents();
    fixture = TestBed.createComponent(HostComponent);
    host = fixture.componentInstance;
    fixture.detectChanges();
    input = fixture.debugElement.query(By.css('input')).nativeElement as HTMLInputElement;
  });

  function type(value: string): void {
    input.value = value;
    input.setSelectionRange(value.length, value.length);
    input.dispatchEvent(new Event('input', { bubbles: true }));
    fixture.detectChanges();
  }

  it('guarda solo dígitos en V/E y muestra separadores de miles', () => {
    type('1234567');
    expect(host.doc.value).toBe('1234567');
    expect(input.value).toBe('1.234.567');
    type('14820310');
    expect(host.doc.value).toBe('14820310');
    expect(input.value).toBe('14.820.310');
  });

  it('reubica el cursor tras los separadores al editar a mitad', () => {
    expect(caretAfterFormat('14.9820.310', '149.820.310', 5, /\d/)).toBe(5);
    expect(caretAfterFormat('123456', '123.456', 3, /\d/)).toBe(4);
  });

  it('cambia a alfanumérico en mayúsculas cuando el tipo es P', () => {
    host.docType.set('P');
    fixture.detectChanges();
    const directive = fixture.debugElement
      .query(By.directive(DocumentNumberMaskDirective))
      .injector.get(DocumentNumberMaskDirective);
    expect(directive.stlDocumentType).toBe('P');
    type('ab-123');
    expect(host.doc.value).toBe('AB-123');
    expect(input.value).toBe('AB-123');
  });
});
