import { Component, signal } from '@angular/core';
import { ComponentFixture, TestBed } from '@angular/core/testing';
import { FormControl, ReactiveFormsModule } from '@angular/forms';
import { By } from '@angular/platform-browser';

import { DateInputComponent } from './date-input.component';

@Component({
  imports: [ReactiveFormsModule, DateInputComponent],
  template: `
    <form>
      <stl-date-input
        [inputId]="inputId"
        [label]="label"
        [helperText]="helperText"
        [required]="required"
        [invalid]="invalid"
        [touched]="touched"
        [min]="min"
        [max]="max"
        [clearable]="clearable()"
        [formControl]="control" />
    </form>
  `,
})
class TestHostComponent {
  inputId = 'birth';
  label = 'Fecha de nacimiento';
  helperText = 'Formato DD/MM/AAAA';
  required = false;
  invalid = false;
  touched = false;
  min: string | null = null;
  max: string | null = null;
  clearable = signal(true);
  control = new FormControl('', { nonNullable: true });
}

function openPicker(fixture: ComponentFixture<TestHostComponent>): void {
  const toggle = fixture.debugElement.query(By.css('button[aria-label="Abrir calendario"]'))
    .nativeElement as HTMLButtonElement;
  toggle.click();
  fixture.detectChanges();
}

function closePicker(fixture: ComponentFixture<TestHostComponent>): void {
  const toggle = fixture.debugElement.query(By.css('button[aria-label="Cerrar calendario"]'))
    ?.nativeElement as HTMLButtonElement | undefined;
  toggle?.click();
  fixture.detectChanges();
}

function pickerPanel(): HTMLElement | null {
  return document.querySelector('.stl-date-pane');
}

describe('DateInputComponent', () => {
  let fixture: ComponentFixture<TestHostComponent>;
  let host: TestHostComponent;
  let input: HTMLInputElement;
  let label: HTMLLabelElement | null;
  let helper: HTMLElement | null;

  beforeEach(async () => {
    await TestBed.configureTestingModule({
      imports: [DateInputComponent],
    }).compileComponents();
  });

  afterEach(() => {
    // Asegura que ningún pane queda colgando entre tests.
    closePicker(fixture);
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

  it('renders the label and helper bound to the input', () => {
    render({ inputId: 'dob', label: 'Nacimiento', helperText: 'DD/MM/AAAA' });
    expect(label?.textContent?.trim()).toContain('Nacimiento');
    expect(input.id).toBe('dob');
    expect(label?.getAttribute('for')).toBe('dob');
    expect(helper?.textContent).toContain('DD/MM/AAAA');
  });

  it('shows the required marker when required', () => {
    render({ required: true });
    expect(label?.textContent).toContain('*');
  });

  it('writes ISO values into the display in local format', () => {
    render();
    host.control.setValue('1990-05-12');
    fixture.detectChanges();
    expect(input.value).toBe('12/05/1990');
  });

  it('emits ISO when the user types a valid DD/MM/AAAA date', () => {
    render();
    input.value = '12/05/1990';
    input.dispatchEvent(new Event('input'));
    fixture.detectChanges();
    expect(host.control.value).toBe('1990-05-12');
  });

  it('maska DD/MM/AAAA mientras se teclea y emite el ISO completo', () => {
    render();
    input.value = '01021990';
    input.dispatchEvent(new Event('input'));
    fixture.detectChanges();
    expect(input.value).toBe('01/02/1990');
    expect(host.control.value).toBe('1990-02-01');
  });

  it('shows a typed-error helper when the format is invalid', () => {
    render();
    input.value = '12/05';
    input.dispatchEvent(new Event('input'));
    fixture.detectChanges();
    const liveHelper = fixture.debugElement.query(By.css('[data-testid="helper"]'))
      ?.nativeElement as HTMLElement | null;
    expect(liveHelper?.textContent).toContain('DD/MM/AAAA');
    expect(liveHelper?.getAttribute('aria-live')).toBe('polite');
    expect(host.control.value).toBe('');
  });

  it('no deja el valor anterior cuando se escribe una fecha inexistente', () => {
    render();
    host.control.setValue('1990-05-12');
    fixture.detectChanges();
    input.value = '31/02/2026';
    input.dispatchEvent(new Event('input'));
    fixture.detectChanges();
    expect(host.control.value).toBe('');
    expect(helper?.textContent).toContain('no existe');
  });

  it('rejects dates that do not exist (31/02)', () => {
    render();
    input.value = '31/02/2024';
    input.dispatchEvent(new Event('input'));
    fixture.detectChanges();
    expect(host.control.value).toBe('');
  });

  it('rejects dates outside the min/max range', () => {
    render({ min: '2020-01-01', max: '2020-12-31' });
    input.value = '15/01/2019';
    input.dispatchEvent(new Event('input'));
    fixture.detectChanges();
    expect(host.control.value).toBe('');
    input.value = '15/06/2020';
    input.dispatchEvent(new Event('input'));
    fixture.detectChanges();
    expect(host.control.value).toBe('2020-06-15');
  });

  it('marks aria-invalid and switches helper color when invalid + touched', () => {
    render({ invalid: true, touched: true });
    expect(input.getAttribute('aria-invalid')).toBe('true');
    expect(helper?.classList.contains('text-(--stl-danger)')).toBe(true);
  });

  it('does not mark aria-invalid when only invalid is true', () => {
    render({ invalid: true, touched: false });
    expect(input.getAttribute('aria-invalid')).toBe('false');
  });

  it('mounts the calendar inside .cdk-overlay-container (not in the host) when opened', () => {
    render();
    expect(pickerPanel()).toBeNull();
    openPicker(fixture);
    const pane = pickerPanel();
    expect(pane).not.toBeNull();
    const overlayContainer = document.querySelector('.cdk-overlay-container');
    expect(overlayContainer).not.toBeNull();
    expect(overlayContainer?.contains(pane)).toBe(true);
    const hostEl = fixture.debugElement.nativeElement as HTMLElement;
    expect(hostEl.querySelector('[role="grid"]')).toBeNull();
  });

  it('opens the calendar popover when the toggle button is clicked', () => {
    render();
    openPicker(fixture);
    const grid = pickerPanel()?.querySelector('[role="grid"]');
    expect(grid).not.toBeNull();
  });

  it('renders 42 day cells in the calendar grid', () => {
    render();
    openPicker(fixture);
    const cells = pickerPanel()?.querySelectorAll('[role="gridcell"]');
    expect(cells?.length).toBe(42);
  });

  it('selects a day when a cell is clicked', () => {
    render();
    openPicker(fixture);
    const cells = pickerPanel()?.querySelectorAll('[role="gridcell"]') ?? [];
    (cells[15] as HTMLButtonElement).click();
    fixture.detectChanges();
    expect(host.control.value).toMatch(/^\d{4}-\d{2}-\d{2}$/);
    expect(input.value).toMatch(/^\d{2}\/\d{2}\/\d{4}$/);
  });

  it('closes the calendar when the toggle button is clicked twice', () => {
    render();
    openPicker(fixture);
    expect(pickerPanel()).not.toBeNull();
    closePicker(fixture);
    expect(pickerPanel()).toBeNull();
  });

  it('disables the input when the control is disabled', () => {
    render();
    host.control.disable();
    fixture.detectChanges();
    expect(input.disabled).toBe(true);
  });

  // ── Drill-down days → months → years ─────────────────────────────────

  describe('drill-down', () => {
    function openPopover(): void {
      openPicker(fixture);
    }

    function headerTitle(): string {
      const pane = pickerPanel();
      if (!pane) return '';
      return pane.querySelector('[aria-live="polite"], button[aria-label="Ver meses"], button[aria-label="Ver años"]')
        ?.textContent?.trim() ?? '';
    }

    it('shows "Mes YYYY" as the clickable header in day view', () => {
      render();
      openPopover();
      expect(headerTitle()).toMatch(/\w+ \d{4}/);
    });

    it('switches to month view when the title is clicked in day view', () => {
      render();
      openPopover();
      (pickerPanel()?.querySelector('button[aria-label="Ver meses"]') as HTMLButtonElement).click();
      fixture.detectChanges();
      expect(headerTitle()).toMatch(/^\d{4}$/);
      const monthCells = pickerPanel()?.querySelectorAll('[role="gridcell"]');
      expect(monthCells?.length).toBe(12);
    });

    it('switches to year view when the title is clicked in month view', () => {
      render();
      openPopover();
      (pickerPanel()?.querySelector('button[aria-label="Ver meses"]') as HTMLButtonElement).click();
      fixture.detectChanges();
      (pickerPanel()?.querySelector('button[aria-label="Ver años"]') as HTMLButtonElement).click();
      fixture.detectChanges();
      expect(headerTitle()).toMatch(/^\d{4} - \d{4}$/);
      const yearCells = pickerPanel()?.querySelectorAll('[role="gridcell"]');
      expect(yearCells?.length).toBe(12);
    });

    it('renders a non-clickable title in year view', () => {
      render();
      openPopover();
      (pickerPanel()?.querySelector('button[aria-label="Ver meses"]') as HTMLButtonElement).click();
      fixture.detectChanges();
      (pickerPanel()?.querySelector('button[aria-label="Ver años"]') as HTMLButtonElement).click();
      fixture.detectChanges();
      const buttonTitle = pickerPanel()?.querySelector('button[aria-label="Ver años"]');
      const textTitle = pickerPanel()?.querySelector('[aria-live="polite"]');
      expect(buttonTitle).toBeNull();
      expect(textTitle).not.toBeNull();
    });

    it('returns to day view with the picked month when a month cell is clicked', () => {
      render();
      openPopover();
      (pickerPanel()?.querySelector('button[aria-label="Ver meses"]') as HTMLButtonElement).click();
      fixture.detectChanges();
      const monthCells = pickerPanel()?.querySelectorAll('[role="gridcell"]') ?? [];
      (monthCells[2] as HTMLButtonElement).click();
      fixture.detectChanges();
      expect(headerTitle()).toMatch(/Marzo \d{4}/);
      const dayCells = pickerPanel()?.querySelectorAll('[role="gridcell"]');
      expect(dayCells?.length).toBe(42);
    });

    it('returns to month view with the picked year when a year cell is clicked', () => {
      render();
      openPopover();
      (pickerPanel()?.querySelector('button[aria-label="Ver meses"]') as HTMLButtonElement).click();
      fixture.detectChanges();
      (pickerPanel()?.querySelector('button[aria-label="Ver años"]') as HTMLButtonElement).click();
      fixture.detectChanges();
      const yearCells = pickerPanel()?.querySelectorAll('[role="gridcell"]') ?? [];
      const picked = yearCells[5] as HTMLButtonElement;
      const pickedYear = Number(picked.textContent?.trim());
      picked.click();
      fixture.detectChanges();
      expect(headerTitle()).toBe(pickedYear.toString());
      const monthCells = pickerPanel()?.querySelectorAll('[role="gridcell"]');
      expect(monthCells?.length).toBe(12);
    });

    it('disables month cells that fall outside the min/max range', () => {
      render({ min: '2024-06-01', max: '2024-12-31' });
      host.control.setValue('2024-08-15');
      fixture.detectChanges();
      openPopover();
      (pickerPanel()?.querySelector('button[aria-label="Ver meses"]') as HTMLButtonElement).click();
      fixture.detectChanges();
      const monthCells = pickerPanel()?.querySelectorAll('[role="gridcell"]') ?? [];
      expect((monthCells[4] as HTMLButtonElement).disabled).toBe(true);
      expect((monthCells[5] as HTMLButtonElement).disabled).toBe(false);
      expect((monthCells[11] as HTMLButtonElement).disabled).toBe(false);
    });

    it('navigates the year view by decade via the chevron buttons', () => {
      render();
      openPopover();
      (pickerPanel()?.querySelector('button[aria-label="Ver meses"]') as HTMLButtonElement).click();
      fixture.detectChanges();
      (pickerPanel()?.querySelector('button[aria-label="Ver años"]') as HTMLButtonElement).click();
      fixture.detectChanges();
      const firstTitle = headerTitle();
      (pickerPanel()?.querySelector('button[aria-label="Década siguiente"]') as HTMLButtonElement).click();
      fixture.detectChanges();
      const nextTitle = headerTitle();
      expect(firstTitle).not.toBe(nextTitle);
      const [start] = firstTitle.split(' - ').map(Number);
      const [nextStart] = nextTitle.split(' - ').map(Number);
      expect(nextStart).toBe((start ?? 0) + 10);
    });

    it('closes the popover with Esc from any view', () => {
      render();
      openPopover();
      (pickerPanel()?.querySelector('button[aria-label="Ver meses"]') as HTMLButtonElement).click();
      fixture.detectChanges();
      (pickerPanel()?.querySelector('button[aria-label="Ver años"]') as HTMLButtonElement).click();
      fixture.detectChanges();
      const yearCells = pickerPanel()?.querySelectorAll('[role="gridcell"]') ?? [];
      (yearCells[0] as HTMLButtonElement).dispatchEvent(
        new KeyboardEvent('keydown', { key: 'Escape', bubbles: true }),
      );
      fixture.detectChanges();
      expect(pickerPanel()).toBeNull();
    });
  });

  it('oculta el botón de limpiar y reserva menos espacio cuando clearable=false', () => {
    render();
    host.control.setValue('2026-09-01');
    fixture.detectChanges();
    expect(fixture.debugElement.query(By.css('button[aria-label="Borrar fecha"]'))).not.toBeNull();
    expect(input.classList.contains('pr-14')).toBe(true);

    host.clearable.set(false);
    fixture.detectChanges();
    expect(fixture.debugElement.query(By.css('button[aria-label="Borrar fecha"]'))).toBeNull();
    expect(input.classList.contains('pr-9')).toBe(true);
    expect(input.value).toBe('01/09/2026');
  });
});