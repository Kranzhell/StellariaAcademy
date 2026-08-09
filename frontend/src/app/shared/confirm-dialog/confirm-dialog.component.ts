import {
  Component,
  ElementRef,
  HostListener,
  effect,
  input,
  output,
  viewChild,
} from '@angular/core';

// =============================================================================
// ConfirmDialogComponent
// =============================================================================
// Dialog modal de confirmación genérico para acciones destructivas
// (soft-delete, unlink). Misma base que <stl-form-dialog> pero con copy
// fijo de "Confirmar / Cancelar" y slot de mensaje. El consumidor decide
// la acción pasando un `confirmTone: 'danger' | 'neutral'`:
//   - 'danger'  → botón rojo (eliminar, desvincular)
//   - 'neutral' → botón accent primario (resto)
// =============================================================================

@Component({
  selector: 'stl-confirm-dialog',
  imports: [],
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

  readonly openChange = output<boolean>();
  readonly confirm = output<void>();
  readonly cancel = output<void>();

  private readonly dialogRef = viewChild<ElementRef<HTMLDialogElement>>('dialog');

  constructor() {
    effect(() => {
      const isOpen = this.open();
      const dialog = this.dialogRef()?.nativeElement;
      if (!dialog) return;
      if (isOpen && !dialog.open) {
        dialog.showModal();
      } else if (!isOpen && dialog.open) {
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
    this.confirm.emit();
    this.openChange.emit(false);
  }

  private emitCancel(): void {
    this.cancel.emit();
    if (this.open()) {
      this.openChange.emit(false);
    }
  }
}
