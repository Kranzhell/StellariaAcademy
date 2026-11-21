import { Component, EventEmitter, Input, Output } from '@angular/core';

// =============================================================================
// AlertComponent
// =============================================================================
// Aviso tinted con borde 1 px y acción opcional (p. ej. «Reintentar»).
// Tipos: danger (estado LAN / 5xx), info (sin registro), success (guardado).
// =============================================================================

@Component({
  selector: 'stl-alert',
  template: `
    <div
      [class]="'flex items-start gap-3 rounded-lg border px-4 py-3 ' + paletteClass()"
      [attr.role]="kind === 'danger' ? 'alert' : 'status'">
      <svg
        class="mt-0.5 shrink-0"
        width="18"
        height="18"
        viewBox="0 0 24 24"
        fill="none"
        stroke="currentColor"
        stroke-width="1.8"
        stroke-linecap="round"
        stroke-linejoin="round"
        aria-hidden="true">
        @switch (kind) {
          @case ('danger') {
            <path d="M10.3 3.9 2.4 17.5A2 2 0 0 0 4.1 20.5h15.8a2 2 0 0 0 1.7-3L13.7 3.9a2 2 0 0 0-3.4 0Z" />
            <path d="M12 9v4 M12 17h.01" />
          }
          @case ('success') {
            <circle cx="12" cy="12" r="9" />
            <path d="m8.5 12 2.5 2.5 4.5-5" />
          }
          @default {
            <circle cx="12" cy="12" r="9" />
            <path d="M12 11v5 M12 8h.01" />
          }
        }
      </svg>
      <div class="flex min-w-0 flex-1 flex-col gap-1">
        <p class="text-[13px] font-semibold leading-snug">{{ title }}</p>
        <p class="text-xs leading-relaxed opacity-90">{{ message }}</p>
        @if (actionLabel) {
          <button
            type="button"
            class="mt-1 w-fit rounded-md border border-current px-3 py-1.5 text-xs font-semibold transition-opacity hover:opacity-80"
            (click)="action.emit()">
            {{ actionLabel }}
          </button>
        }
      </div>
    </div>
  `,
})
export class AlertComponent {
  @Input({ required: true }) kind: 'danger' | 'info' | 'success' = 'info';
  @Input({ required: true }) title = '';
  @Input({ required: true }) message = '';
  @Input() actionLabel: string | null = null;
  @Output() readonly action = new EventEmitter<void>();

  protected paletteClass(): string {
    switch (this.kind) {
      case 'danger':
        return 'border-(--stl-danger) bg-(--stl-danger-bg) text-(--stl-danger)';
      case 'success':
        return 'border-(--badge-grade-excelente-border) bg-(--badge-grade-excelente-bg) text-(--badge-grade-excelente-fg)';
      default:
        return 'border-(--stl-info-border) bg-(--stl-info-bg) text-(--stl-info)';
    }
  }
}
