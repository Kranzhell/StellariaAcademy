import { Component, signal } from '@angular/core';
import { ComponentFixture, TestBed } from '@angular/core/testing';
import { By } from '@angular/platform-browser';

import { ConfirmDialogComponent } from './confirm-dialog.component';

@Component({
  imports: [ConfirmDialogComponent],
  template: `
    <stl-confirm-dialog
      [open]="open()"
      [title]="title()"
      [message]="message()"
      [confirmLabel]="confirmLabel()"
      [cancelLabel]="cancelLabel()"
      [confirmTone]="confirmTone()"
      (cancel)="cancelCount.set(cancelCount() + 1)"
      (confirm)="confirmCount.set(confirmCount() + 1)"
      (openChange)="open.set($event)" />
  `,
})
class TestHostComponent {
  open = signal(false);
  title = signal('Eliminar persona');
  message = signal('¿Seguro que deseas eliminar a Ada Lovelace?');
  confirmLabel = signal('Eliminar');
  cancelLabel = signal('Cancelar');
  confirmTone = signal<'danger' | 'neutral'>('danger');
  cancelCount = signal(0);
  confirmCount = signal(0);
}

describe('ConfirmDialogComponent', () => {
  let fixture: ComponentFixture<TestHostComponent>;
  let host: TestHostComponent;
  let dialog: HTMLDialogElement;
  let confirmButton: HTMLButtonElement;
  let cancelButton: HTMLButtonElement;

  beforeEach(async () => {
    if (!HTMLDialogElement.prototype.showModal) {
      HTMLDialogElement.prototype.showModal = function (): void {
        this.setAttribute('open', '');
      };
    }
    if (!HTMLDialogElement.prototype.close) {
      HTMLDialogElement.prototype.close = function (): void {
        this.removeAttribute('open');
      };
    }
    await TestBed.configureTestingModule({
      imports: [ConfirmDialogComponent],
    }).compileComponents();
  });

  function render(overrides: Partial<TestHostComponent> = {}): void {
    fixture = TestBed.createComponent(TestHostComponent);
    host = fixture.componentInstance;
    Object.assign(host, overrides);
    fixture.detectChanges();
    dialog = fixture.debugElement.query(By.css('dialog')).nativeElement;
    cancelButton = fixture.debugElement.queryAll(By.css('button[type="button"]'))[0]
      .nativeElement;
    confirmButton = fixture.debugElement
      .query(By.css('[data-testid^="confirm-"]'))
      .nativeElement;
  }

  function openDialog(): void {
    host.open.set(true);
    fixture.detectChanges();
  }

  it('opens when [open] is set to true', () => {
    render();
    openDialog();
    expect(dialog.hasAttribute('open')).toBe(true);
  });

  it('closes when [open] is set to false', () => {
    render();
    openDialog();
    host.open.set(false);
    fixture.detectChanges();
    expect(dialog.hasAttribute('open')).toBe(false);
  });

  it('emits confirm and closes when the confirm button is clicked', () => {
    render();
    openDialog();
    confirmButton.click();
    fixture.detectChanges();
    expect(host.confirmCount()).toBe(1);
    expect(host.open()).toBe(false);
  });

  it('emits cancel and closes when the cancel button is clicked', () => {
    render();
    openDialog();
    cancelButton.click();
    fixture.detectChanges();
    expect(host.cancelCount()).toBe(1);
    expect(host.open()).toBe(false);
  });

  it('emits cancel and closes when the backdrop is clicked', () => {
    render();
    openDialog();
    dialog.dispatchEvent(new MouseEvent('click', { bubbles: true }));
    fixture.detectChanges();
    expect(host.cancelCount()).toBe(1);
    expect(host.open()).toBe(false);
  });

  it('renders the danger button with red styling when confirmTone is "danger"', () => {
    render();
    const button = fixture.debugElement.query(By.css('[data-testid="confirm-danger"]'));
    expect(button).not.toBeNull();
    expect(button.nativeElement.className).toContain('bg-(--color-danger)');
  });

  it('renders the neutral button with accent styling when confirmTone is "neutral"', () => {
    render({ confirmTone: signal<'danger' | 'neutral'>('neutral') });
    const button = fixture.debugElement.query(By.css('[data-testid="confirm-neutral"]'));
    expect(button).not.toBeNull();
    expect(button.nativeElement.className).toContain('bg-(--color-accent)');
  });

  it('renders the title and message', () => {
    render();
    expect(fixture.nativeElement.textContent).toContain('Eliminar persona');
    expect(fixture.nativeElement.textContent).toContain('¿Seguro que deseas eliminar a Ada Lovelace?');
  });
});
