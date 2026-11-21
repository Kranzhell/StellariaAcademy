import { Component, Input } from '@angular/core';

/** Spinner SVG unificado: replace los `<svg>` inline repetidos en los forms. */
@Component({
  selector: 'stl-spinner',
  template: `
    <svg
      class="animate-spin"
      [attr.width]="size"
      [attr.height]="size"
      viewBox="0 0 24 24"
      fill="none"
      aria-hidden="true">
      <circle cx="12" cy="12" r="9" stroke="currentColor" stroke-opacity="0.25" stroke-width="3" />
      <path
        d="M21 12a9 9 0 0 0-9-9"
        stroke="currentColor"
        stroke-width="3"
        stroke-linecap="round" />
    </svg>
  `,
})
export class SpinnerComponent {
  @Input() size = 16;
}
