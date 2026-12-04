import { Component, input } from '@angular/core';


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