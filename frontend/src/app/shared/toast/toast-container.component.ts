import { Component, inject } from '@angular/core';

import { ToastService, ToastTone } from './toast.service';

// =============================================================================
// ToastContainerComponent
// =============================================================================
// Region viva de notificaciones. Se monta una sola vez en el shell.
// `role="status"` + `aria-live="polite"` para lectores de pantalla; los
// errores llevan ademas `role="alert"` por su urgencia.
// =============================================================================

@Component({
  selector: 'stl-toast-container',
  imports: [],
  templateUrl: './toast-container.component.html',
  styleUrl: './toast-container.component.scss',
})
export class ToastContainerComponent {
  protected readonly toastService = inject(ToastService);

  protected toneClass(tone: ToastTone): string {
    switch (tone) {
      case 'success':
        return 'border-(--color-accent) bg-(--color-accent-warm-soft) text-(--color-text)';
      case 'error':
        return 'border-(--color-danger-border) bg-(--color-danger-soft) text-(--color-danger)';
      default:
        return 'border-(--color-border) bg-(--color-surface) text-(--color-text)';
    }
  }

  protected iconFor(tone: ToastTone): string {
    switch (tone) {
      case 'success':
        return 'check_circle';
      case 'error':
        return 'error';
      default:
        return 'info';
    }
  }
}
