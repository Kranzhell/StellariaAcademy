import {
  Component,
  ElementRef,
  HostListener,
  effect,
  inject,
  input,
  output,
  viewChild,
} from '@angular/core';

import { OverlayHostService } from '@shared/overlay-host/overlay-host.service';
import { IconComponent } from '@shared/icon/icon.component';


@Component({
  selector: 'stl-confirm-dialog',
  imports: [IconComponent],
  templateUrl: './confirm-dialog.component.html',
  styleUrl: './confirm-dialog.component.scss',
})
export class ConfirmDialogComponent {
  readonly open = input(false);
  readonly title = input('');
  readonly message = input('');
  readonly confirmLabel = input('Confirmar');
  readonly cancelLabel = input('Cancelar');
  readonly confirmTone = input<'danger' | 'neutral'>('neutral');
  readonly submitting = input(false);
  readonly confirmDisabled = input(false);
  readonly errorMessage = input<string | null>(null);

  readonly openChange = output<boolean>();
  readonly confirm = output<void>();
  readonly cancel = output<void>();

  private readonly dialogRef = viewChild<ElementRef<HTMLDialogElement>>('dialog');
  private readonly overlayHost = inject(OverlayHostService);

  constructor() {
    effect(() => {
      const isOpen = this.open();
      const dialog = this.dialogRef()?.nativeElement;
      if (!dialog) return;
      if (isOpen && !dialog.open) {
        dialog.showModal();
        this.overlayHost.attachTo(dialog);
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

  protected onConfirmClick(): void {
    if (this.submitting() || this.confirmDisabled()) {
      return;
    }
    this.confirm.emit();
  }

  private emitCancel(): void {
    if (this.submitting()) {
      return;
    }
    this.cancel.emit();
    if (this.open()) {
      this.openChange.emit(false);
    }
  }
}
