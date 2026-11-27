import { Component } from '@angular/core';
import { ComponentFixture, TestBed } from '@angular/core/testing';
import { FormControl, ReactiveFormsModule } from '@angular/forms';
import { By } from '@angular/platform-browser';

import { SelectComponent, SelectOption } from './select.component';

@Component({
  imports: [ReactiveFormsModule, SelectComponent],
  template: `
    <form>
      <stl-select
        [inputId]="inputId"
        [label]="label"
        [helperText]="helperText"
        [placeholder]="placeholder"
        [required]="required"
        [options]="options"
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
  placeholder = '';
  required = false;
  invalid = false;
  touched = false;
  options: SelectOption[] = [
    { value: 'a', label: 'Opción A' },
    { value: 'b', label: 'Opción B' },
    { value: 'c', label: 'Opción C' },
  ];
  control = new FormControl('', { nonNullable: true });
}

describe('SelectComponent', () => {
  let fixture: ComponentFixture<TestHostComponent>;
  let host: TestHostComponent;
  let select: HTMLSelectElement;
  let label: HTMLLabelElement | null;
  let helper: HTMLElement | null;

  beforeEach(async () => {
    await TestBed.configureTestingModule({
      imports: [SelectComponent],
    }).compileComponents();
  });

  function render(overrides: Partial<TestHostComponent> = {}): void {
    fixture = TestBed.createComponent(TestHostComponent);
    host = fixture.componentInstance;
    Object.assign(host, overrides);
    fixture.detectChanges();
    select = fixture.debugElement.query(By.css('select')).nativeElement as HTMLSelectElement;
    label = fixture.debugElement.query(By.css('label'))?.nativeElement ?? null;
    helper = fixture.debugElement.query(By.css('[data-testid="helper"]'))?.nativeElement ?? null;
  }

  it('renders the label bound to the select via for/id', () => {
    render({ inputId: 'gender', label: 'Género' });
    expect(label?.textContent?.trim()).toBe('Género');
    expect(select.id).toBe('gender');
    expect(label?.getAttribute('for')).toBe('gender');
  });

  it('renders an option for each entry plus the placeholder when given', () => {
    render({ inputId: 'x', placeholder: 'Selecciona…' });
    const options = Array.from(select.options);
    expect(options).toHaveLength(4);
    expect(options[0].textContent?.trim()).toBe('Selecciona…');
    expect(options[0].disabled).toBe(true);
    expect(options[0].selected).toBe(true);
    expect(options[0].hidden).toBe(true);
    expect(options[1].textContent?.trim()).toBe('Opción A');
    expect(options[1].value).toBe('a');
  });

  it('renders a disabled default placeholder when no placeholder is given', () => {
    render({ inputId: 'x' });
    const options = Array.from(select.options);
    expect(options).toHaveLength(4);
    expect(options[0].textContent?.trim()).toBe('Selecciona una opción…');
    expect(options[0].disabled).toBe(true);
    expect(options[0].selected).toBe(true);
    expect(select.value).toBe('');
  });

  it('does not add a default placeholder when the options already include an empty value', () => {
    render({
      inputId: 'x',
      options: [
        { value: '', label: 'Sin asignar' },
        { value: 'a', label: 'Opción A' },
      ],
    });
    const options = Array.from(select.options);
    expect(options).toHaveLength(2);
    expect(options[0].textContent?.trim()).toBe('Sin asignar');
    expect(options[0].disabled).toBe(false);
  });

  it('renderiza opciones consecutivas con el mismo group dentro de un optgroup', () => {
    render({
      inputId: 'levels',
      placeholder: 'Selecciona…',
      options: [
        { value: 'p1', label: '1.er Nivel', group: 'Preescolar' },
        { value: 'p2', label: '2.do Nivel', group: 'Preescolar' },
        { value: 'g1', label: '1.er Grado', group: 'Primaria' },
      ],
    });
    const groups = fixture.debugElement.queryAll(By.css('optgroup'));
    expect(groups).toHaveLength(2);
    expect((groups[0].nativeElement as HTMLOptGroupElement).label).toBe('Preescolar');
    expect(groups[0].nativeElement.querySelectorAll('option')).toHaveLength(2);
    expect((groups[1].nativeElement as HTMLOptGroupElement).label).toBe('Primaria');
    expect(select.options[0].textContent?.trim()).toBe('Selecciona…');
  });

  it('emite el valor de una opción contenida en un optgroup', () => {
    render({
      inputId: 'levels',
      options: [
        { value: 'p1', label: '1.er Nivel', group: 'Preescolar' },
        { value: 'g1', label: '1.er Grado', group: 'Primaria' },
      ],
    });
    select.value = 'g1';
    select.dispatchEvent(new Event('change'));
    fixture.detectChanges();
    expect(host.control.value).toBe('g1');
  });

  it('reflects the value written via ControlValueAccessor', () => {
    render({ inputId: 'x' });
    host.control.setValue('b');
    fixture.detectChanges();
    expect(select.value).toBe('b');
  });

  it('emits onChange when the user changes the selection', () => {
    render({ inputId: 'x' });
    select.value = 'c';
    select.dispatchEvent(new Event('change'));
    fixture.detectChanges();
    expect(host.control.value).toBe('c');
  });

  it('shows the helper text in default state', () => {
    render({ inputId: 'x', helperText: 'Requerido' });
    expect(helper?.textContent).toContain('Requerido');
  });

  it('marks aria-invalid and switches helper color when invalid + touched are true', () => {
    render({ inputId: 'x', helperText: 'Requerido', invalid: true, touched: true });
    expect(select.getAttribute('aria-invalid')).toBe('true');
    expect(helper?.classList.contains('text-(--stl-danger)')).toBe(true);
  });

  it('does not mark aria-invalid when invalid is true but touched is false', () => {
    render({ inputId: 'x', invalid: true, touched: false });
    expect(select.getAttribute('aria-invalid')).toBe('false');
  });

  it('disables the select when the control is disabled', () => {
    render({ inputId: 'x' });
    host.control.disable();
    fixture.detectChanges();
    expect(select.disabled).toBe(true);
  });

  it('sets the native required attribute when required is true so :invalid can mark the empty state', () => {
    render({ inputId: 'x', placeholder: 'Selecciona…', required: true });
    expect(select.hasAttribute('required')).toBe(true);
    host.control.setValue('a');
    fixture.detectChanges();
    expect(select.value).toBe('a');
  });
});
