import {
  Component,
  ElementRef,
  HostListener,
  TemplateRef,
  computed,
  effect,
  inject,
  input,
  output,
  signal,
  viewChild,
} from '@angular/core';
import { NgTemplateOutlet } from '@angular/common';

import { OverlayHostService } from '@shared/overlay-host/overlay-host.service';
import { IconComponent } from '@shared/icon/icon.component';


@Component({
  selector: 'stl-form-dialog',
  imports: [NgTemplateOutlet, IconComponent],
  templateUrl: './form-dialog.component.html',
  styleUrl: './form-dialog.component.scss',
})
export class FormDialogComponent {
  readonly open = input(false);
  readonly title = input('');
  readonly submitLabel = input('Guardar');
  readonly cancelLabel = input('Cancelar');
  readonly submitting = input(false);
  readonly errorMessage = input<string | null>(null);
  readonly formId = input('');

  private readonly derivedFormId = signal('');
  protected readonly effectiveFormId = computed(
    () => this.formId() || this.derivedFormId(),
  );

  readonly openChange = output<boolean>();
  readonly cancel = output<void>();

  private readonly dialogRef = viewChild<ElementRef<HTMLDialogElement>>('dialog');
  readonly customFooter = input<TemplateRef<unknown> | null>(null);
  protected readonly hasCustomFooter = computed(() => this.customFooter() !== null);
  private readonly overlayHost = inject(OverlayHostService);

  constructor() {
    effect(() => {
      const isOpen = this.open();
      const dialog = this.dialogRef()?.nativeElement;
      if (!dialog) return;
      if (isOpen && !dialog.open) {
        dialog.showModal();
        this.overlayHost.attachTo(dialog);
        this.derivedFormId.set(dialog.querySelector('form')?.id ?? '');
      } else if (!isOpen && dialog.open) {
        this.overlayHost.restore();
        dialog.close();
      }
    });
  }

  @HostListener('close')
  protected onNativeClose(): void {
    if (this.open()) {
      this.openChange.emit(false);
    }
  }

  @HostListener('click', ['$event'])
  protected onBackdropClick(event: MouseEvent): void {
    if (event.target === this.dialogRef()?.nativeElement) {
      this.emitCancel();
    }
  }

  protected onCancelClick(): void {
    this.emitCancel();
  }

  protected onSubmitClick(event: MouseEvent): void {
    if (this.effectiveFormId()) {
      return;
    }
    const form = this.dialogRef()?.nativeElement.querySelector('form');
    if (form) {
      event.preventDefault();
      form.requestSubmit();
    }
  }

  private emitCancel(): void {
    this.cancel.emit();
    if (this.open()) {
      this.openChange.emit(false);
    }
  }
}
