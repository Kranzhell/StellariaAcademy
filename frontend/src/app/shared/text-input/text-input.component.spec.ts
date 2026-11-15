import { Component } from '@angular/core';
import { ComponentFixture, TestBed } from '@angular/core/testing';
import { FormControl, FormGroup, ReactiveFormsModule, Validators } from '@angular/forms';
import { By } from '@angular/platform-browser';

import { TextInputComponent } from './text-input.component';

@Component({
  imports: [ReactiveFormsModule, TextInputComponent],
  template: `
    <form>
      <stl-text-input
        [inputId]="inputId"
        [label]="label"
        [helperText]="helperText"
        [type]="type"
        [required]="required"
        [autocomplete]="autocomplete"
        [placeholder]="placeholder"
        [minlength]="minlength"
        [maxlength]="maxlength"
        [invalid]="invalid"
        [touched]="touched"
        [formControl]="control" />
    </form>
  `,
})
class TestHostComponent {
  inputId = '';
  label = '';
  helperText = '';
  type: 'text' | 'email' | 'search' | 'tel' | 'url' | 'number' = 'text';
  required = false;
  autocomplete = 'off';
  placeholder = '';
  minlength: number | null = null;
  maxlength: number | null = null;
  invalid = false;
  touched = false;
  control = new FormControl('', { nonNullable: true });
}

@Component({
  imports: [ReactiveFormsModule, TextInputComponent],
  template: `<stl-text-input inputId="numeric" type="number" [formControl]="control" />`,
})
class NumberHostComponent {
  control = new FormControl<number | null>(null);
}

describe('TextInputComponent', () => {
  let fixture: ComponentFixture<TestHostComponent>;
  let host: TestHostComponent;
  let input: HTMLInputElement;
  let label: HTMLLabelElement | null;
  let helper: HTMLElement | null;

  beforeEach(async () => {
    await TestBed.configureTestingModule({
      imports: [TextInputComponent],
    }).compileComponents();
  });

  function render(overrides: Partial<TestHostComponent> = {}): void {
    fixture = TestBed.createComponent(TestHostComponent);
    host = fixture.componentInstance;
    Object.assign(host, overrides);
    fixture.detectChanges();
    input = fixture.debugElement.query(By.css('input')).nativeElement as HTMLInputElement;
    label = fixture.debugElement.query(By.css('label'))?.nativeElement ?? null;
    helper = fixture.debugElement.query(By.css('[data-testid="helper"]'))?.nativeElement ?? null;
  }

  it('renders the label bound to the input via for/id', () => {
    render({ inputId: 'email', label: 'Correo' });
    expect(label?.textContent?.trim()).toBe('Correo');
    expect(input.id).toBe('email');
    expect(label?.getAttribute('for')).toBe('email');
  });

  it('reflects the value written via ControlValueAccessor', () => {
    render({ inputId: 'x' });
    host.control.setValue('hello');
    fixture.detectChanges();
    expect(input.value).toBe('hello');
  });

  it('emits onChange when the user types', () => {
    render({ inputId: 'x' });
    input.value = 'typed';
    input.dispatchEvent(new Event('input'));
    fixture.detectChanges();
    expect(host.control.value).toBe('typed');
  });

  it('shows the helper text in default state', () => {
    render({ inputId: 'x', helperText: 'Solo letras' });
    expect(helper?.textContent).toContain('Solo letras');
  });

  it('marks aria-invalid and switches helper color when invalid + touched are true', () => {
    render({ inputId: 'x', helperText: 'Requerido', invalid: true, touched: true });
    expect(input.getAttribute('aria-invalid')).toBe('true');
    expect(helper?.classList.contains('text-(--color-danger)')).toBe(true);
  });

  it('does not mark aria-invalid when invalid is true but touched is false', () => {
    render({ inputId: 'x', invalid: true, touched: false });
    expect(input.getAttribute('aria-invalid')).toBe('false');
  });

  it('disables the input when the control is disabled', () => {
    render({ inputId: 'x' });
    host.control.disable();
    fixture.detectChanges();
    expect(input.disabled).toBe(true);
  });

  it('clears the visible text when the control is reset to an empty string', () => {
    render({ inputId: 'x' });
    host.control.setValue('consulta');
    fixture.detectChanges();
    expect(input.value).toBe('consulta');

    host.control.setValue('');
    fixture.detectChanges();
    expect(input.value).toBe('');
  });

  it('emits number | null for type="number" instead of strings', () => {
    const numericFixture = TestBed.createComponent(NumberHostComponent);
    numericFixture.detectChanges();
    const numericInput = numericFixture.debugElement.query(By.css('input'))
      .nativeElement as HTMLInputElement;

    numericInput.value = '42';
    numericInput.dispatchEvent(new Event('input'));
    numericFixture.detectChanges();
    expect(numericFixture.componentInstance.control.value).toBe(42);

    numericInput.value = '';
    numericInput.dispatchEvent(new Event('input'));
    numericFixture.detectChanges();
    expect(numericFixture.componentInstance.control.value).toBeNull();
  });
});