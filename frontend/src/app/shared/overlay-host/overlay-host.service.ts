import { Injectable, inject } from '@angular/core';
import { OverlayContainer } from '@angular/cdk/overlay';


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