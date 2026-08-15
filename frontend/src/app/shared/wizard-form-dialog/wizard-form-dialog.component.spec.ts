import { Component, signal } from '@angular/core';
import { ComponentFixture, TestBed } from '@angular/core/testing';
import { By } from '@angular/platform-browser';

import { WizardStep } from '@shared/wizard-steps/wizard-steps.component';

import { WizardFormDialogComponent } from './wizard-form-dialog.component';

const STEPS: ReadonlyArray<WizardStep> = [
  { id: 'identity', label: 'Identidad' },
  { id: 'document', label: 'Documento' },
  { id: 'contact', label: 'Contacto' },
];

@Component({
  imports: [WizardFormDialogComponent],
  template: `
    <stl-wizard-form-dialog
      [open]="open()"
      [title]="title()"
      [steps]="steps"
      [currentStep]="currentStep()"
      [submitting]="submitting()"
      [errorMessage]="errorMessage()"
      [formId]="formId()"
      [submitLabel]="submitLabel()"
      [cancelLabel]="cancelLabel()"
      (openChange)="open.set($event)"
      (cancel)="cancelCount.set(cancelCount() + 1)"
      (next)="onNext()"
      (previous)="onPrevious()"
      (submit)="submitCount.set(submitCount() + 1)">
      <form [id]="formId()" novalidate>
        <fieldset [hidden]="currentStep() !== 0"><legend>Identidad</legend></fieldset>
        <fieldset [hidden]="currentStep() !== 1"><legend>Documento</legend></fieldset>
        <fieldset [hidden]="currentStep() !== 2"><legend>Contacto</legend></fieldset>
      </form>
    </stl-wizard-form-dialog>
  `,
})
class TestHostComponent {
  open = signal(false);
  title = signal('Crear persona');
  steps = STEPS;
  currentStep = signal(0);
  submitting = signal(false);
  errorMessage = signal<string | null>(null);
  formId = signal('test-wizard-form');
  submitLabel = signal('Crear persona');
  cancelLabel = signal('Cancelar');
  cancelCount = signal(0);
  submitCount = signal(0);
  nextCount = signal(0);
  prevCount = signal(0);

  onNext(): void {
    this.nextCount.set(this.nextCount() + 1);
    if (this.currentStep() < this.steps.length - 1) {
      this.currentStep.update((n) => n + 1);
    }
  }

  onPrevious(): void {
    this.prevCount.set(this.prevCount() + 1);
    if (this.currentStep() > 0) {
      this.currentStep.update((n) => n - 1);
    }
  }
}

describe('WizardFormDialogComponent', () => {
  let fixture: ComponentFixture<TestHostComponent>;
  let host: TestHostComponent;
  let dialog: HTMLDialogElement;
  let prevButton: HTMLButtonElement;
  let cancelButton: HTMLButtonElement;
  let nextButton: HTMLButtonElement | undefined;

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
      imports: [WizardFormDialogComponent],
    }).compileComponents();
  });

  function render(): void {
    fixture = TestBed.createComponent(TestHostComponent);
    host = fixture.componentInstance;
    fixture.detectChanges();
    dialog = fixture.debugElement.query(By.css('dialog')).nativeElement;
    prevButton = fixture.debugElement.query(By.css('[data-testid="wizard-prev"]'))?.nativeElement;
    cancelButton = fixture.debugElement
      .queryAll(By.css('footer button'))
      .find((b) => b.nativeElement.textContent?.trim() === 'Cancelar')?.nativeElement;
    nextButton = fixture.debugElement.query(By.css('[data-testid="wizard-next"]'))?.nativeElement;
  }

  function openDialog(): void {
    host.open.set(true);
    fixture.detectChanges();
  }

  it('renders the wizard steps inside the dialog body when open', () => {
    render();
    openDialog();
    const stepper = fixture.debugElement.query(By.css('stl-wizard-steps'));
    expect(stepper).toBeTruthy();
    expect(dialog.hasAttribute('open')).toBe(true);
  });

  it('disables Atrás on the first step', () => {
    render();
    openDialog();
    expect(prevButton.disabled).toBe(true);
  });

  it('emits next and lets the consumer advance the step', () => {
    render();
    openDialog();
    expect(host.currentStep()).toBe(0);
    expect(nextButton).toBeDefined();
    nextButton!.click();
    fixture.detectChanges();
    expect(host.nextCount()).toBe(1);
    expect(host.currentStep()).toBe(1);
  });

  it('emits previous and lets the consumer rewind the step', () => {
    render();
    openDialog();
    host.currentStep.set(2);
    fixture.detectChanges();
    expect(prevButton.disabled).toBe(false);
    prevButton.click();
    fixture.detectChanges();
    expect(host.prevCount()).toBe(1);
    expect(host.currentStep()).toBe(1);
  });

  it('replaces Siguiente with submit on the last step', () => {
    render();
    openDialog();
    host.currentStep.set(2);
    fixture.detectChanges();
    const buttons = fixture.debugElement.queryAll(By.css('footer button'));
    const lastButton = buttons[buttons.length - 1].nativeElement;
    expect(lastButton.getAttribute('type')).toBe('submit');
    expect(lastButton.textContent).toContain('Crear persona');
    lastButton.click();
    fixture.detectChanges();
    expect(host.submitCount()).toBe(1);
  });

  it('emits cancel when Cancelar is clicked', () => {
    render();
    openDialog();
    cancelButton.click();
    fixture.detectChanges();
    expect(host.cancelCount()).toBe(1);
  });

  it('renders submitting state on the submit button', () => {
    render();
    openDialog();
    host.currentStep.set(2);
    host.submitting.set(true);
    fixture.detectChanges();
    const buttons = fixture.debugElement.queryAll(By.css('footer button'));
    const lastButton = buttons[buttons.length - 1].nativeElement;
    expect(lastButton.disabled).toBe(true);
    expect(lastButton.textContent).toContain('Crear persona');
  });

  it('reflects errorMessage from form-dialog header', () => {
    render();
    openDialog();
    host.errorMessage.set('No se pudo crear la persona.');
    fixture.detectChanges();
    const alert = fixture.debugElement.query(By.css('[role="alert"]'));
    expect(alert).toBeTruthy();
    expect(alert.nativeElement.textContent).toContain('No se pudo crear la persona.');
  });

  it('projects the consumer form inside the dialog body', () => {
    render();
    openDialog();
    const form = fixture.debugElement.query(By.css('form'));
    expect(form).toBeTruthy();
    const fieldsets = fixture.debugElement.queryAll(By.css('fieldset'));
    expect(fieldsets.length).toBe(3);
  });
});
