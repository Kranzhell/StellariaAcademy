import { Component } from '@angular/core';
import { ComponentFixture, TestBed } from '@angular/core/testing';
import { FormControl, ReactiveFormsModule } from '@angular/forms';
import { By } from '@angular/platform-browser';

import { TextInputComponent } from '@shared/text-input/text-input.component';
import { IntegerMaskDirective } from './integer.mask.directive';

@Component({
  imports: [ReactiveFormsModule, TextInputComponent, IntegerMaskDirective],
  template: `
    <stl-text-input
      [formControl]="capacity"
      type="number"
      stlIntegerMask
      [stlMin]="1"
      [stlMax]="999" />
  `,
})
class HostComponent {
  capacity = new FormControl<number | null>(30);
}

describe('IntegerMaskDirective', () => {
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

  it('descarta decimales y mantiene el control como entero acotado', () => {
    input.value = '12.75';
    input.dispatchEvent(new Event('input', { bubbles: true }));
    fixture.detectChanges();
    expect(host.capacity.value).toBe(999);
    expect(input.value).toBe('999');
  });

  it('acota el valor al rango permitido', () => {
    input.value = '0';
    input.dispatchEvent(new Event('input', { bubbles: true }));
    fixture.detectChanges();
    expect(host.capacity.value).toBe(1);
    input.value = '1500';
    input.dispatchEvent(new Event('input', { bubbles: true }));
    fixture.detectChanges();
    expect(host.capacity.value).toBe(999);
  });
});
