import { Injectable, inject } from '@angular/core';
import { OverlayContainer } from '@angular/cdk/overlay';

// =============================================================================
// OverlayHostService
// =============================================================================
// Repara `.cdk-overlay-container` dentro del `<dialog>` activo para que los
// overlays CDK (popovers, menús, etc.) se rendericen en el mismo top-layer
// que el modal nativo. Sin esto, el pane queda en `<body>` y queda por debajo
// del backdrop del dialog cuando hay stacking contexts creados por
// `display: flex` o `transform`.
//
// Uso:
//   private readonly host = inject(OverlayHostService);
//   …
//   this.host.attachTo(dialogElement);   // después de showModal()
//   this.host.restore();                 // antes de close()
//
// Idempotente: attach/restore múltiples veces no duplican DOM ni rompen
// el estado.
// =============================================================================

@Injectable({ providedIn: 'root' })
export class OverlayHostService {
  private readonly overlayContainer = inject(OverlayContainer);
  private currentHost: HTMLElement | null = null;
  private previousParent: HTMLElement | null = null;

  attachTo(host: HTMLElement): void {
    const container = this.overlayContainer.getContainerElement();
    if (!container) return;
    if (this.currentHost === host && container.parentElement === host) {
      return;
    }
    if (container.parentElement !== host) {
      this.previousParent = container.parentElement;
      host.appendChild(container);
    }
    this.currentHost = host;
  }

  restore(): void {
    const container = this.overlayContainer.getContainerElement();
    if (!container) return;
    const target = this.previousParent ?? document.body;
    if (container.parentElement !== target) {
      target.appendChild(container);
    }
    this.currentHost = null;
    this.previousParent = null;
  }
}