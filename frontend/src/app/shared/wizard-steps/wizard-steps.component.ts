/* Hallmark · component: wizard-steps · genre: editorial · theme: Stellaria
 * states: default · hovered · focus-visible
 * contrast: pass (46–50)
 * Field Sheet · stepper presentacional dumb para wizards de 2-3 pasos
 */
import { Component, input } from '@angular/core';

// =============================================================================
// WizardStepsComponent
// =============================================================================
// Stepper visual presentacional para wizards de 2-3 pasos. Cada paso se
// muestra como un circulo numerado + etiqueta + separador. El paso
// activo se renderiza con accent (color primario); los inactivos con
// tono muted. El componente es dumb: no maneja state, no emite eventos,
// solo refleja `currentIndex`.
// =============================================================================

export interface WizardStep {
  readonly id: string;
  readonly label: string;
}

@Component({
  selector: 'stl-wizard-steps',
  templateUrl: './wizard-steps.component.html',
  styleUrl: './wizard-steps.component.scss',
})
export class WizardStepsComponent {
  readonly steps = input<ReadonlyArray<WizardStep>>([]);
  readonly currentIndex = input(0);
}