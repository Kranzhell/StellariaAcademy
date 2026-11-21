import { Component, inject } from '@angular/core';

import { ToastService, ToastTone } from './toast.service';
import { IconComponent } from '@shared/icon/icon.component';
import type { IconName } from '@shared/icon/icon.registry';

// =============================================================================
// ToastContainerComponent
// =============================================================================
// Region viva de notificaciones. Se monta una sola vez en el shell.
// `role="status"` + `aria-live="polite"` para lectores de pantalla; los
// errores llevan ademas `role="alert"` por su urgencia.
// =============================================================================

@Component({
  selector: 'stl-toast-container',
  imports: [IconComponent],
  templateUrl: './toast-container.component.html',
  styleUrl: './toast-container.component.scss',
})
export class ToastContainerComponent {
  protected readonly toastService = inject(ToastService);

  protected toneClass(tone: ToastTone): string {
    switch (tone) {
      case 'success':
        return 'border-(--stl-accent-solid) bg-(--stl-info-bg) text-(--stl-ink)';
      case 'error':
        return 'border-(--stl-danger-border-token) bg-(--stl-danger-bg) text-(--stl-danger)';
      default:
        return 'border-(--stl-border-subtle) bg-(--stl-card) text-(--stl-ink)';
    }
  }

  protected iconFor(tone: ToastTone): IconName {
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
