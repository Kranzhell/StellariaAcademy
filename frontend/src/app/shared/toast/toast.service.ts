import { Injectable, signal } from '@angular/core';

// =============================================================================
// ToastService
// =============================================================================
// Notificaciones efimeras globales para feedback de acciones sin modal
// (crear, editar, borrar, cerrar un lapso, errores de red). El componente
// <stl-toast-container> se monta una vez en el shell y consume este servicio.
//
// Reglas:
//   - Maximo 4 toasts visibles; los mas viejos se descartan.
//   - Auto-dismiss a los 5 s; el usuario puede cerrarlos antes.
//   - Texto vacio se ignora.
// =============================================================================

export type ToastTone = 'success' | 'error' | 'info';

export interface ToastMessage {
  readonly id: number;
  readonly tone: ToastTone;
  readonly text: string;
}

const MAX_VISIBLE = 4;
const DEFAULT_DURATION_MS = 5000;

@Injectable({ providedIn: 'root' })
export class ToastService {
  private readonly _toasts = signal<readonly ToastMessage[]>([]);
  readonly toasts = this._toasts.asReadonly();

  private nextId = 1;
  private readonly timers = new Map<number, ReturnType<typeof setTimeout>>();

  success(text: string): void {
    this.show('success', text);
  }

  error(text: string): void {
    this.show('error', text);
  }

  info(text: string): void {
    this.show('info', text);
  }

  dismiss(id: number): void {
    const timer = this.timers.get(id);
    if (timer !== undefined) {
      clearTimeout(timer);
      this.timers.delete(id);
    }
    this._toasts.update((list) => list.filter((toast) => toast.id !== id));
  }

  clear(): void {
    for (const timer of this.timers.values()) {
      clearTimeout(timer);
    }
    this.timers.clear();
    this._toasts.set([]);
  }

  private show(tone: ToastTone, text: string): void {
    const trimmed = text.trim();
    if (!trimmed) {
      return;
    }
    const toast: ToastMessage = { id: this.nextId++, tone, text: trimmed };
    this._toasts.update((list) => [...list, toast].slice(-MAX_VISIBLE));
    const timer = setTimeout(() => this.dismiss(toast.id), DEFAULT_DURATION_MS);
    this.timers.set(toast.id, timer);
  }
}
