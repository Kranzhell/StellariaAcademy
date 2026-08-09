import { Component } from '@angular/core';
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
  control = new FormControl('', { nonNullable: true });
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

  it('shows a typed-error helper when the format is invalid', () => {
    render();
    input.value = '12-05-1990';
    input.dispatchEvent(new Event('input'));
    fixture.detectChanges();
    const liveHelper = fixture.debugElement.query(By.css('[data-testid="helper"]'))
      ?.nativeElement as HTMLElement | null;
    expect(liveHelper?.textContent).toContain('DD/MM/AAAA');
    expect(host.control.value).toBe('');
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
    expect(helper?.classList.contains('text-(--color-danger)')).toBe(true);
  });

  it('does not mark aria-invalid when only invalid is true', () => {
    render({ invalid: true, touched: false });
    expect(input.getAttribute('aria-invalid')).toBe('false');
  });

  it('opens the calendar popover when the toggle button is clicked', () => {
    render();
    const toggle = fixture.debugElement.query(By.css('button[aria-label="Abrir calendario"]'))
      .nativeElement as HTMLButtonElement;
    toggle.click();
    fixture.detectChanges();
    const grid = fixture.debugElement.query(By.css('[role="grid"]'));
    expect(grid).not.toBeNull();
  });

  it('renders 42 day cells in the calendar grid', () => {
    render();
    fixture.debugElement.query(By.css('button[aria-label="Abrir calendario"]'))
      .nativeElement.click();
    fixture.detectChanges();
    const cells = fixture.debugElement.queryAll(By.css('[role="gridcell"]'));
    expect(cells.length).toBe(42);
  });

  it('selects a day when a cell is clicked', () => {
    render();
    fixture.debugElement.query(By.css('button[aria-label="Abrir calendario"]'))
      .nativeElement.click();
    fixture.detectChanges();
    const cells = fixture.debugElement.queryAll(By.css('[role="gridcell"]'));
    (cells[15]?.nativeElement as HTMLButtonElement).click();
    fixture.detectChanges();
    expect(host.control.value).toMatch(/^\d{4}-\d{2}-\d{2}$/);
    expect(input.value).toMatch(/^\d{2}\/\d{2}\/\d{4}$/);
  });

  it('closes the calendar when the toggle button is clicked twice', () => {
    render();
    const toggle = fixture.debugElement.query(By.css('button[aria-label="Abrir calendario"]'))
      .nativeElement as HTMLButtonElement;
    toggle.click();
    fixture.detectChanges();
    toggle.click();
    fixture.detectChanges();
    const grid = fixture.debugElement.query(By.css('[role="grid"]'));
    expect(grid).toBeNull();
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
      fixture.debugElement.query(By.css('button[aria-label="Abrir calendario"]'))
        .nativeElement.click();
      fixture.detectChanges();
    }

    function headerTitle(): string {
      return fixture.debugElement.query(By.css('[aria-live="polite"], button[aria-label="Ver meses"], button[aria-label="Ver años"]'))
        ?.nativeElement.textContent?.trim() ?? '';
    }

    it('shows "Mes YYYY" as the clickable header in day view', () => {
      render();
      openPopover();
      expect(headerTitle()).toMatch(/\w+ \d{4}/);
    });

    it('switches to month view when the title is clicked in day view', () => {
      render();
      openPopover();
      fixture.debugElement.query(By.css('button[aria-label="Ver meses"]'))
        .nativeElement.click();
      fixture.detectChanges();
      expect(headerTitle()).toMatch(/^\d{4}$/);
      const monthCells = fixture.debugElement.queryAll(By.css('[role="gridcell"]'));
      expect(monthCells.length).toBe(12);
    });

    it('switches to year view when the title is clicked in month view', () => {
      render();
      openPopover();
      fixture.debugElement.query(By.css('button[aria-label="Ver meses"]'))
        .nativeElement.click();
      fixture.detectChanges();
      fixture.debugElement.query(By.css('button[aria-label="Ver años"]'))
        .nativeElement.click();
      fixture.detectChanges();
      expect(headerTitle()).toMatch(/^\d{4} - \d{4}$/);
      const yearCells = fixture.debugElement.queryAll(By.css('[role="gridcell"]'));
      expect(yearCells.length).toBe(12);
    });

    it('renders a non-clickable title in year view', () => {
      render();
      openPopover();
      fixture.debugElement.query(By.css('button[aria-label="Ver meses"]'))
        .nativeElement.click();
      fixture.detectChanges();
      fixture.debugElement.query(By.css('button[aria-label="Ver años"]'))
        .nativeElement.click();
      fixture.detectChanges();
      const buttonTitle = fixture.debugElement.query(By.css('button[aria-label="Ver años"]'));
      const textTitle = fixture.debugElement.query(By.css('[aria-live="polite"]'));
      expect(buttonTitle).toBeNull();
      expect(textTitle).not.toBeNull();
    });

    it('returns to day view with the picked month when a month cell is clicked', () => {
      render();
      openPopover();
      fixture.debugElement.query(By.css('button[aria-label="Ver meses"]'))
        .nativeElement.click();
      fixture.detectChanges();
      // Pick the third month cell (Marzo)
      const monthCells = fixture.debugElement.queryAll(By.css('[role="gridcell"]'));
      (monthCells[2]?.nativeElement as HTMLButtonElement).click();
      fixture.detectChanges();
      expect(headerTitle()).toMatch(/Marzo \d{4}/);
      const dayCells = fixture.debugElement.queryAll(By.css('[role="gridcell"]'));
      expect(dayCells.length).toBe(42);
    });

    it('returns to month view with the picked year when a year cell is clicked', () => {
      render();
      openPopover();
      fixture.debugElement.query(By.css('button[aria-label="Ver meses"]'))
        .nativeElement.click();
      fixture.detectChanges();
      fixture.debugElement.query(By.css('button[aria-label="Ver años"]'))
        .nativeElement.click();
      fixture.detectChanges();
      const yearCells = fixture.debugElement.queryAll(By.css('[role="gridcell"]'));
      const picked = yearCells[5]?.nativeElement as HTMLButtonElement;
      const pickedYear = Number(picked.textContent?.trim());
      picked.click();
      fixture.detectChanges();
      expect(headerTitle()).toBe(pickedYear.toString());
      const monthCells = fixture.debugElement.queryAll(By.css('[role="gridcell"]'));
      expect(monthCells.length).toBe(12);
    });

    it('disables month cells that fall outside the min/max range', () => {
      render({ min: '2024-06-01', max: '2024-12-31' });
      host.control.setValue('2024-08-15');
      fixture.detectChanges();
      openPopover();
      fixture.debugElement.query(By.css('button[aria-label="Ver meses"]'))
        .nativeElement.click();
      fixture.detectChanges();
      const monthCells = fixture.debugElement.queryAll(By.css('[role="gridcell"]'));
      // May (index 4) is fully before min 2024-06-01
      expect((monthCells[4]?.nativeElement as HTMLButtonElement).disabled).toBe(true);
      // June (index 5) has June 1 = min, valid
      expect((monthCells[5]?.nativeElement as HTMLButtonElement).disabled).toBe(false);
      // December (index 11) is the last fully-valid month
      expect((monthCells[11]?.nativeElement as HTMLButtonElement).disabled).toBe(false);
    });

    it('navigates the year view by decade via the chevron buttons', () => {
      render();
      openPopover();
      fixture.debugElement.query(By.css('button[aria-label="Ver meses"]'))
        .nativeElement.click();
      fixture.detectChanges();
      fixture.debugElement.query(By.css('button[aria-label="Ver años"]'))
        .nativeElement.click();
      fixture.detectChanges();
      const firstTitle = headerTitle();
      fixture.debugElement.query(By.css('button[aria-label="Década siguiente"]'))
        .nativeElement.click();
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
      fixture.debugElement.query(By.css('button[aria-label="Ver meses"]'))
        .nativeElement.click();
      fixture.detectChanges();
      fixture.debugElement.query(By.css('button[aria-label="Ver años"]'))
        .nativeElement.click();
      fixture.detectChanges();
      const yearCells = fixture.debugElement.queryAll(By.css('[role="gridcell"]'));
      (yearCells[0]?.nativeElement as HTMLButtonElement).dispatchEvent(
        new KeyboardEvent('keydown', { key: 'Escape', bubbles: true }),
      );
      fixture.detectChanges();
      const grid = fixture.debugElement.query(By.css('[role="grid"]'));
      expect(grid).toBeNull();
    });
  });
});