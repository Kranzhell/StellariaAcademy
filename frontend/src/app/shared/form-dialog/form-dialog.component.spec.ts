import { Component, signal } from '@angular/core';
import { ComponentFixture, TestBed } from '@angular/core/testing';
import { By } from '@angular/platform-browser';

import { FormDialogComponent } from './form-dialog.component';

@Component({
  imports: [FormDialogComponent],
  template: `
    <stl-form-dialog
      [open]="open()"
      [title]="title()"
      [submitLabel]="submitLabel()"
      [cancelLabel]="cancelLabel()"
      [submitting]="submitting()"
      [errorMessage]="errorMessage()"
      [formId]="formId()"
      (cancel)="cancelCount.set(cancelCount() + 1)"
      (openChange)="open.set($event)">
      <form [id]="formId()">
        <label>
          Nombre
          <input type="text" />
        </label>
      </form>
    </stl-form-dialog>
  `,
})
class TestHostComponent {
  open = signal(false);
  title = signal('Crear');
  submitLabel = signal('Guardar');
  cancelLabel = signal('Cancelar');
  submitting = signal(false);
  errorMessage = signal<string | null>(null);
  formId = signal('test-form');
  cancelCount = signal(0);
}

@Component({
  imports: [FormDialogComponent],
  template: `
    <stl-form-dialog [open]="open()" title="Sin formId" (openChange)="open.set($event)">
      <form (submit)="submits = submits + 1">
        <input type="text" name="nombre" />
      </form>
    </stl-form-dialog>
  `,
})
class FallbackHostComponent {
  open = signal(false);
  submits = 0;
}

describe('FormDialogComponent', () => {
  let fixture: ComponentFixture<TestHostComponent>;
  let host: TestHostComponent;
  let dialog: HTMLDialogElement;
  let cancelButton: HTMLButtonElement;
  let submitButton: HTMLButtonElement;

  beforeEach(async () => {
    // JSDOM no implementa showModal/close en HTMLDialogElement.prototype.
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
      imports: [FormDialogComponent],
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
    submitButton = fixture.debugElement.query(By.css('button[type="submit"]')).nativeElement;
  }

  it('opens the dialog when [open] is set to true after init', () => {
    render();
    host.open.set(true);
    fixture.detectChanges();
    expect(dialog.hasAttribute('open')).toBe(true);
  });

  it('closes the dialog when [open] is set to false after being open', () => {
    render();
    host.open.set(true);
    fixture.detectChanges();
    host.open.set(false);
    fixture.detectChanges();
    expect(dialog.hasAttribute('open')).toBe(false);
  });

  it('opens the dialog when [open] is true on the initial render', () => {
    render({ open: signal(true) });
    fixture.detectChanges();
    expect(dialog.hasAttribute('open')).toBe(true);
  });

  it('emits cancel when the cancel button is clicked and synchronizes [open]', () => {
    render();
    host.open.set(true);
    fixture.detectChanges();
    cancelButton.click();
    fixture.detectChanges();
    expect(host.cancelCount()).toBe(1);
    expect(host.open()).toBe(false);
    expect(dialog.hasAttribute('open')).toBe(false);
  });

  it('closes the dialog when the backdrop is clicked', () => {
    render();
    host.open.set(true);
    fixture.detectChanges();
    dialog.dispatchEvent(new MouseEvent('click', { bubbles: true }));
    fixture.detectChanges();
    expect(host.open()).toBe(false);
    expect(host.cancelCount()).toBe(1);
  });

  it('disables submit while submitting is true', () => {
    render({ submitting: signal(true) });
    expect(submitButton.disabled).toBe(true);
  });

  it('associates the submit button with the projected form via the formId attribute', () => {
    render();
    expect(submitButton.getAttribute('form')).toBe('test-form');
    const form = fixture.debugElement.query(By.css('form')).nativeElement as HTMLFormElement;
    expect(form.id).toBe('test-form');
  });

  it('shows the errorMessage block when errorMessage is non-null', () => {
    render({ errorMessage: signal('fallo algo') });
    const alert = fixture.debugElement.query(By.css('[role="alert"]'));
    expect(alert?.nativeElement.textContent).toContain('fallo algo');
  });

  it('hides the errorMessage block when errorMessage is null', () => {
    render();
    const alert = fixture.debugElement.query(By.css('[role="alert"]'));
    expect(alert).toBeNull();
  });

  it('resolves the id of the projected form when [formId] is omitted', () => {
    const fallbackFixture = TestBed.createComponent(TestHostComponentNoId);
    fallbackFixture.componentInstance.open.set(true);
    fallbackFixture.detectChanges();

    const button = fallbackFixture.debugElement.query(By.css('button[type="submit"]'))
      .nativeElement as HTMLButtonElement;
    expect(button.getAttribute('form')).toBe('fallback-form');
  });

  it('submits programmatically when neither formId nor form id exist', () => {
    const fallbackFixture = TestBed.createComponent(FallbackHostComponent);
    fallbackFixture.componentInstance.open.set(true);
    fallbackFixture.detectChanges();

    const button = fallbackFixture.debugElement.query(By.css('button[type="submit"]'))
      .nativeElement as HTMLButtonElement;
    button.click();
    fallbackFixture.detectChanges();

    expect(fallbackFixture.componentInstance.submits).toBe(1);
  });
});

@Component({
  imports: [FormDialogComponent],
  template: `
    <stl-form-dialog [open]="open()" title="Form con id" (openChange)="open.set($event)">
      <form id="fallback-form">
        <input type="text" name="nombre" />
      </form>
    </stl-form-dialog>
  `,
})
class TestHostComponentNoId {
  open = signal(false);
}
