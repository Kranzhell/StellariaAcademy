import { Component } from '@angular/core';
import { ComponentFixture, TestBed } from '@angular/core/testing';
import { FormControl, ReactiveFormsModule } from '@angular/forms';
import { By } from '@angular/platform-browser';

import { TextInputComponent } from '@shared/text-input/text-input.component';
import { CodeMaskDirective } from './code.mask.directive';

@Component({
  imports: [ReactiveFormsModule, TextInputComponent, CodeMaskDirective],
  template: `<stl-text-input [formControl]="code" stlCodeMask />`,
})
class HostComponent {
  code = new FormControl('', { nonNullable: true });
}

describe('CodeMaskDirective', () => {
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

  it('normaliza RIF y códigos DEA a mayúsculas sin caracteres extraños', () => {
    input.value = 'j-12345678-9/pe';
    input.dispatchEvent(new Event('input', { bubbles: true }));
    fixture.detectChanges();
    expect(host.code.value).toBe('J-12345678-9PE');
    expect(input.value).toBe('J-12345678-9PE');
  });
});
