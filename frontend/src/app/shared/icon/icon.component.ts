import { ChangeDetectionStrategy, Component, computed, input } from '@angular/core';

import { ICON_PATHS, type IconName } from './icon.registry';

/**
 * Icono SVG en línea. Reemplaza a las ligaduras de fuente de iconos:
 * el tamaño lo gobierna el `font-size` heredado del `class` del consumidor
 * (`text-base`, `text-xl`, …) gracias a `width/height: 1em`.
 *
 * Los trazos se renderizan como `<path>` nativos: sin `innerHTML` y sin
 * `DomSanitizer`. Un nombre desconocido produce un SVG vacío sin lanzar.
 */
@Component({
  selector: 'stl-icon',
  standalone: true,
  changeDetection: ChangeDetectionStrategy.OnPush,
  template: `
    <svg
      xmlns="http://www.w3.org/2000/svg"
      viewBox="0 0 24 24"
      width="1em"
      height="1em"
      fill="none"
      stroke="currentColor"
      stroke-width="1.8"
      stroke-linecap="round"
      stroke-linejoin="round"
      aria-hidden="true">
      @for (d of paths(); track d) {
        <svg:path [attr.d]="d" />
      }
    </svg>
  `,
  styles: `
    :host {
      display: inline-flex;
      align-items: center;
      justify-content: center;
      line-height: 0;
    }
    svg {
      display: block;
      width: 1em;
      height: 1em;
    }
  `,
})
export class IconComponent {
  /** Nombre ligature del icono (mismo valor que en los arrays `icon: '…'`). */
  readonly name = input.required<IconName>();

  /** Trazos `d` a pintar; vacío si el nombre no está en el registro. */
  readonly paths = computed<readonly string[]>(() => ICON_PATHS[this.name()] ?? []);
}
