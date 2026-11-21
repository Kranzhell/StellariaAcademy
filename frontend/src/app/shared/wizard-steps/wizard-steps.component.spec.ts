import { Component } from '@angular/core';
import { ComponentFixture, TestBed } from '@angular/core/testing';
import { By } from '@angular/platform-browser';

import { WizardStepsComponent, WizardStep } from './wizard-steps.component';

@Component({
  imports: [WizardStepsComponent],
  template: `
    <stl-wizard-steps [steps]="steps" [currentIndex]="currentIndex" />
  `,
})
class TestHostComponent {
  steps: ReadonlyArray<WizardStep> = [
    { id: 'identity', label: 'Identidad' },
    { id: 'document', label: 'Documento' },
    { id: 'contact', label: 'Contacto' },
  ];
  currentIndex = 0;
}

describe('WizardStepsComponent', () => {
  let fixture: ComponentFixture<TestHostComponent>;
  let host: TestHostComponent;

  beforeEach(async () => {
    await TestBed.configureTestingModule({
      imports: [WizardStepsComponent],
    }).compileComponents();
  });

  function render(overrides: Partial<TestHostComponent> = {}): void {
    fixture = TestBed.createComponent(TestHostComponent);
    host = fixture.componentInstance;
    Object.assign(host, overrides);
    fixture.detectChanges();
  }

  it('renders one list item per step in the order given', () => {
    render();
    const items = fixture.debugElement.queryAll(By.css('li'));
    expect(items.length).toBe(3);
    expect(items[0]?.nativeElement.textContent).toContain('Identidad');
    expect(items[1]?.nativeElement.textContent).toContain('Documento');
    expect(items[2]?.nativeElement.textContent).toContain('Contacto');
  });

  it('marks the current step with aria-current="step" and accent background', () => {
    render({ currentIndex: 1 });
    const items = fixture.debugElement.queryAll(By.css('li'));
    const currentCircle = items[1]?.query(By.css('span'));
    expect(currentCircle?.nativeElement.getAttribute('aria-current')).toBe('step');
    expect(currentCircle?.nativeElement.className).toContain('bg-(--stl-accent-solid)');
  });

  it('does not mark non-current steps with aria-current', () => {
    render({ currentIndex: 0 });
    const items = fixture.debugElement.queryAll(By.css('li'));
    expect(items[0]?.query(By.css('span'))?.nativeElement.getAttribute('aria-current')).toBe('step');
    expect(items[1]?.query(By.css('span'))?.nativeElement.getAttribute('aria-current')).toBeNull();
    expect(items[2]?.query(By.css('span'))?.nativeElement.getAttribute('aria-current')).toBeNull();
  });

  it('renders circles with sequential numbers starting at 1', () => {
    render();
    const circles = fixture.debugElement.queryAll(By.css('li > span:first-child'));
    expect(circles[0]?.nativeElement.textContent?.trim()).toBe('1');
    expect(circles[1]?.nativeElement.textContent?.trim()).toBe('2');
    expect(circles[2]?.nativeElement.textContent?.trim()).toBe('3');
  });

  it('renders the list with an accessible aria-label', () => {
    render();
    const ol = fixture.debugElement.query(By.css('ol'));
    expect(ol?.nativeElement.getAttribute('aria-label')).toBe('Pasos del asistente');
  });

  it('renders separator between steps but not after the last one', () => {
    render();
    const separators = fixture.debugElement.queryAll(By.css('li > span[aria-hidden="true"]'));
    expect(separators.length).toBe(2);
  });
});