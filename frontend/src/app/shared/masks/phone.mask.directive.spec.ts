import { Component } from '@angular/core';
import { ComponentFixture, TestBed } from '@angular/core/testing';
import { FormControl, ReactiveFormsModule } from '@angular/forms';
import { By } from '@angular/platform-browser';

import { TextInputComponent } from '@shared/text-input/text-input.component';
import { PhoneMaskDirective } from './phone.mask.directive';

@Component({
  imports: [ReactiveFormsModule, TextInputComponent, PhoneMaskDirective],
  template: `<stl-text-input [formControl]="phone" stlPhoneMask />`,
})
class HostComponent {
  phone = new FormControl('', { nonNullable: true });
}

describe('PhoneMaskDirective', () => {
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

  it('bloquea letras y aplica el formato venezolano', () => {
    type('abc04141231234');
    expect(host.phone.value).toBe('0414-123.1234');
    expect(input.value).toBe('0414-123.1234');
  });

  it('formatea el prefijo internacional +58', () => {
    type('+584141231234');
    expect(host.phone.value).toBe('+58 414-123.1234');
    expect(input.value).toBe('+58 414-123.1234');
  });

  it('acepta pegar con separadores mixtos', () => {
    type('0424-1234567');
    expect(host.phone.value).toBe('0424-123.4567');
  });
});
