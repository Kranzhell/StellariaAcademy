import { Component, Input } from '@angular/core';

// =============================================================================
// ConstellationBackdropComponent
// =============================================================================
// Constelacion decorativa grande, posicionada absoluted detras del
// contenido. 5-7 puntos conectados por lineas finas (Tier A CSS art,
// sin assets). Pensada como capa de fondo atmosferica para login
// y setup; el usuario la nota en el peripheral vision sin que
// compita con el form.
//
// Variantes: 'login' (Cruz del Norte simplificada) y 'setup'
// (asterismo de 5 estrellas con una estrella central). Diferentes
// para autenticar la variacion estructural de Hallmark.
// =============================================================================

@Component({
  selector: 'stl-constellation-backdrop',
  imports: [],
  templateUrl: './constellation-backdrop.component.html',
  styleUrl: './constellation-backdrop.component.scss',
})
export class ConstellationBackdropComponent {
  @Input({ required: true }) variant: 'login' | 'setup' = 'login';
  @Input() opacity = 0.06;
}