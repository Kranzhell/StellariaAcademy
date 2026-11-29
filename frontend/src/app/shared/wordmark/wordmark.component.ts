import { Component, Input } from '@angular/core';

// =============================================================================
// WordmarkComponent
// =============================================================================
// Isotipo + wordmark de Stellaria Academy. Constelacion de 5 puntos
// conectados por lineas finas (Tier A CSS art, sin assets externos).
// 'Stellaria' significa 'de las estrellas'; la marca evoca un asterismo
// escolar de cinco puntas.
//
// Tamaños:
//   - 'sm' (default): header del shell (~28px)
//   - 'lg': heroes de login y setup (~96px)
//
// Color del trazo: --stl-accent-solid (brand purple) por defecto; se puede
// sobreescribir via la propiedad de CSS currentColor en el contenedor.
// =============================================================================

@Component({
  selector: 'stl-wordmark',
  imports: [],
  templateUrl: './wordmark.component.html',
  styleUrl: './wordmark.component.scss',
})
export class WordmarkComponent {
  @Input() size: 'sm' | 'lg' = 'sm';
  /** En rail se oculta el bloque de texto y queda solo el emblema. */
  @Input() compact = false;
}