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
      [submitting]="submitting()"
      [errorMessage]="errorMessage()"
      (cancel)="cancelCount.set(cancelCount() + 1)"
      (confirm)="onConfirm()"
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
  submitting = signal(false);
  errorMessage = signal<string | null>(null);
  cancelCount = signal(0);
  confirmCount = signal(0);
  /** Simula el cierre exitoso que haría el padre en `next`. */
  closeOnConfirm = true;

  onConfirm(): void {
    this.confirmCount.set(this.confirmCount() + 1);
    if (this.closeOnConfirm) {
      this.open.set(false);
    }
  }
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

  it('emits confirm without closing; the parent closes on success', () => {
    render({ closeOnConfirm: false });
    openDialog();
    confirmButton.click();
    fixture.detectChanges();
    expect(host.confirmCount()).toBe(1);
    expect(host.open()).toBe(true);
    expect(dialog.hasAttribute('open')).toBe(true);

    host.open.set(false);
    fixture.detectChanges();
    expect(dialog.hasAttribute('open')).toBe(false);
  });

  it('keeps the dialog open and renders the error message when the action fails', () => {
    render({ closeOnConfirm: false });
    openDialog();
    confirmButton.click();
    fixture.detectChanges();

    host.errorMessage.set('No se pudo eliminar: el registro tiene dependencias.');
    fixture.detectChanges();

    expect(dialog.hasAttribute('open')).toBe(true);
    const error = fixture.debugElement.query(By.css('[data-testid="confirm-error"]'));
    expect(error?.nativeElement.textContent).toContain('No se pudo eliminar');
  });

  it('disables the actions and blocks cancel/backdrop while submitting', () => {
    render({ closeOnConfirm: false, submitting: signal(true) });
    openDialog();

    expect(confirmButton.disabled).toBe(true);
    expect(cancelButton.disabled).toBe(true);

    dialog.dispatchEvent(new MouseEvent('click', { bubbles: true }));
    fixture.detectChanges();
    expect(host.cancelCount()).toBe(0);
    expect(host.open()).toBe(true);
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
    expect(button.nativeElement.className).toContain('bg-(--stl-danger)');
  });

  it('renders the neutral button with accent styling when confirmTone is "neutral"', () => {
    render({ confirmTone: signal<'danger' | 'neutral'>('neutral') });
    const button = fixture.debugElement.query(By.css('[data-testid="confirm-neutral"]'));
    expect(button).not.toBeNull();
    expect(button.nativeElement.className).toContain('bg-(--stl-accent-solid)');
  });

  it('renders the title and message', () => {
    render();
    expect(fixture.nativeElement.textContent).toContain('Eliminar persona');
    expect(fixture.nativeElement.textContent).toContain('¿Seguro que deseas eliminar a Ada Lovelace?');
  });
});
