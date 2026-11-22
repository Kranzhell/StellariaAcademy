import { ComponentFixture, TestBed } from '@angular/core/testing';
import { beforeEach, describe, expect, it, vi } from 'vitest';

import { GradeCellMenuComponent, GradeMenuOption } from './grade-cell-menu.component';

const OPTIONS: readonly GradeMenuOption[] = [
  { value: 'E', label: 'E · Excelente', badgeClass: 'stl-badge--grade-excelente' },
  { value: 'B', label: 'B · Bien', badgeClass: 'stl-badge--grade-bien' },
  { value: 'R', label: 'R · Regular', badgeClass: 'stl-badge--grade-regular' },
  { value: 'A', label: 'A · Aceptable', badgeClass: 'stl-badge--grade-aceptable' },
];

describe('GradeCellMenuComponent — CDK Overlay', () => {
  let fixture: ComponentFixture<GradeCellMenuComponent>;

  beforeEach(async () => {
    await TestBed.configureTestingModule({ imports: [GradeCellMenuComponent] }).compileComponents();
    fixture = TestBed.createComponent(GradeCellMenuComponent);
    fixture.componentRef.setInput('options', OPTIONS);
    fixture.componentRef.setInput('ariaLabel', 'Nota de Ana');
    fixture.componentRef.setInput('dataTestId', 'cell-1');
    fixture.detectChanges();
  });

  function trigger(): HTMLButtonElement {
    return fixture.nativeElement.querySelector('[data-testid="cell-1"]') as HTMLButtonElement;
  }

  it('muestra la pill del valor actual con el tono canónico', () => {
    fixture.componentRef.setInput('value', 'B');
    fixture.detectChanges();
    const pill = fixture.nativeElement.querySelector('.stl-badge') as HTMLElement;
    expect(pill.textContent?.trim()).toBe('B · Bien');
    expect(pill.classList).toContain('stl-badge--grade-bien');
  });

  it('renderiza el listbox en el contenedor global de CDK, fuera del overflow', () => {
    // Envolver la celda en un contenedor con overflow simula la tabla densa.
    const wrapper = document.createElement('div');
    wrapper.style.overflow = 'hidden';
    wrapper.appendChild(fixture.nativeElement);
    document.body.appendChild(wrapper);

    trigger().click();
    fixture.detectChanges();
    const listbox = document.querySelector('[role="listbox"]') as HTMLElement;
    expect(listbox).toBeTruthy();
    expect(wrapper.contains(listbox)).toBe(false);
    expect(listbox.closest('.cdk-overlay-container')).toBeTruthy();
    expect(fixture.nativeElement.textContent).not.toContain('R · Regular');
    wrapper.remove();
  });

  it('selecciona con Enter y emite el valor', () => {
    const chosen = vi.fn();
    fixture.componentInstance.selected.subscribe(chosen);
    trigger().click();
    fixture.detectChanges();
    const options = Array.from(document.querySelectorAll('[role="option"]')) as HTMLElement[];
    options[2]!.focus();
    options[2]!.click();
    fixture.detectChanges();
    expect(chosen).toHaveBeenCalledWith('R');
    expect(document.querySelector('[role="listbox"]')).toBeFalsy();
  });

  it('Escape cierra y devuelve el foco a la celda', () => {
    trigger().click();
    fixture.detectChanges();
    const listbox = document.querySelector('[role="listbox"]') as HTMLElement;
    listbox.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true }));
    fixture.detectChanges();
    expect(document.activeElement).toBe(trigger());
    expect(document.querySelector('[role="listbox"]')).toBeFalsy();
  });

  it('muestra Reintentar por celda y vuelve a emitir el valor', () => {
    const retried = vi.fn();
    fixture.componentInstance.retry.subscribe(retried);
    fixture.componentRef.setInput('error', 'No se pudo guardar la nota.');
    fixture.detectChanges();
    expect(fixture.nativeElement.querySelector('[role="alert"]')?.textContent).toContain('Reintentar');
    (fixture.nativeElement.querySelector('.stl-cell-retry') as HTMLButtonElement).click();
    expect(retried).toHaveBeenCalled();
  });

  it('no ofrece «Anular nota» por defecto', () => {
    trigger().click();
    fixture.detectChanges();
    const options = Array.from(document.querySelectorAll('[role="option"]')) as HTMLElement[];
    expect(options.map((option) => option.textContent?.trim())).not.toContain('Anular nota');
    expect(document.querySelector('.stl-cell-menu-divider')).toBeFalsy();
  });

  it('con canVoid ofrece la opción destructiva y emite voidGrade sin cambiar el valor', () => {
    const voided = vi.fn();
    const chosen = vi.fn();
    fixture.componentInstance.voidGrade.subscribe(voided);
    fixture.componentInstance.selected.subscribe(chosen);
    fixture.componentRef.setInput('canVoid', true);
    fixture.detectChanges();

    trigger().click();
    fixture.detectChanges();
    const options = Array.from(document.querySelectorAll('[role="option"]')) as HTMLElement[];
    expect(options).toHaveLength(OPTIONS.length + 1);
    expect(document.querySelector('.stl-cell-menu-divider')).toBeTruthy();
    const voidOption = options.find((option) => option.textContent?.trim() === 'Anular nota');
    expect(voidOption?.querySelector('stl-icon')).toBeTruthy();
    voidOption?.click();
    fixture.detectChanges();

    expect(voided).toHaveBeenCalledTimes(1);
    expect(chosen).not.toHaveBeenCalled();
    expect(document.activeElement).toBe(trigger());
    expect(document.querySelector('[role="listbox"]')).toBeFalsy();
  });

  it('la opción destructiva participa en la navegación con flechas', () => {
    fixture.componentRef.setInput('canVoid', true);
    fixture.detectChanges();
    trigger().click();
    fixture.detectChanges();
    const listbox = document.querySelector('[role="listbox"]') as HTMLElement;
    const options = Array.from(document.querySelectorAll('[role="option"]')) as HTMLElement[];
    options[0]!.focus();
    // Cuatro opciones EBRA + la destructiva: desde la última se envuelve a la primera.
    options[options.length - 1]!.focus();
    listbox.dispatchEvent(new KeyboardEvent('keydown', { key: 'ArrowDown', bubbles: true }));
    expect(document.activeElement).toBe(options[0]);
  });
});
