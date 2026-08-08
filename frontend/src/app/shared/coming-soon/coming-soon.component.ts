import { Component, Input } from '@angular/core';
import { RouterLink } from '@angular/router';

// =============================================================================
// ComingSoonComponent
// =============================================================================
// Estado vacio compartido para features en scaffolding. Antes, las 6
// features placeholder (academic-calendar, teacher, directory, enrollment,
// scheduling, grading) renderizaban '<p>home works!</p>', un wireframe
// visible si el Director exploraba la nav. Esta componente da una
// experiencia honesta: dice que el modulo esta en construccion, da una
// pista de que hara, y vuelve al dashboard. Es el primer caso real de
// reutilizacion entre features, por lo que justifica la creacion de la
// carpeta shared/ (AGENTS.md la diferia hasta este momento).
//
// Selector: stl-coming-soon. Pensado para colocarse dentro de un <main>
// con padding; no aplica fondo propio.
// =============================================================================

@Component({
  selector: 'stl-coming-soon',
  imports: [RouterLink],
  templateUrl: './coming-soon.component.html',
  styleUrl: './coming-soon.component.scss',
})
export class ComingSoonComponent {
  @Input({ required: true }) featureName!: string;
  @Input({ required: true }) featureDescription!: string;
  @Input({ required: true }) icon!: string;
}