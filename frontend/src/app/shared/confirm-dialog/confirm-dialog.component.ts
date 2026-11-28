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

// =============================================================================
// ConfirmDialogComponent
// =============================================================================
// Dialog modal de confirmación genérico para acciones destructivas
// (soft-delete, unlink). Misma base que <stl-form-dialog> pero con copy
// fijo de "Confirmar / Cancelar" y slot de mensaje. El consumidor decide
// la acción pasando un `confirmTone: 'danger' | 'neutral'`:
//   - 'danger'  → botón rojo (eliminar, desvincular)
//   - 'neutral' → botón accent primario (resto)
//
// Contrato asíncrono: `confirm` SOLO emite; el diálogo NO se cierra solo.
// El padre ejecuta la petición, marca `submitting` mientras espera y cierra
// con `[open]="false"` en el `next`. Si el backend falla, escribe el texto en
// `errorMessage`, que se pinta dentro del modal sin cerrarlo.
//
// Mientras `submitting` es true se bloquean cancelar, ESC y el backdrop para
// no perder el feedback de un borrado en vuelo.
//
// Mientras el dialog está abierto, OverlayHostService reubica
// `.cdk-overlay-container` dentro del <dialog> nativo (mismo trato que
// <stl-form-dialog>) para que cualquier popover CDK proyectado (no se
// usa hoy, pero queda coherente) viva en el mismo top-layer del modal.
// =============================================================================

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
  /** Bloquea solo el botón de confirmar (p. ej. mientras carga un impacto). */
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
