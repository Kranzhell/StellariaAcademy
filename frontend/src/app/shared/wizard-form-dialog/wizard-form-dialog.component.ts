/* Hallmark · component: wizard-form-dialog · genre: editorial · theme: Stellaria
 * states: default · submitting · error
 * contrast: pass (inherits form-dialog tokens)
 * Field Sheet · wrapper de <stl-form-dialog> que añade stepper y navegación
 * Atrás/Siguiente|Crear para wizards de 2-3 pasos. El consumer proyecta
 * los fieldsets por step; el dialog se encarga de la nav.
 */
import {
  Component,
  TemplateRef,
  ViewChild,
  computed,
  input,
  output,
} from '@angular/core';

import { FormDialogComponent } from '@shared/form-dialog/form-dialog.component';
import { WizardStepsComponent, WizardStep } from '@shared/wizard-steps/wizard-steps.component';
import { IconComponent } from '@shared/icon/icon.component';

// =============================================================================
// WizardFormDialogComponent
// =============================================================================
// Wrapper reutilizable sobre <stl-form-dialog> para wizards de 2-3 pasos.
// Combina:
//   - <stl-wizard-steps> como stepper visual al tope del body
//   - footer propio con navegación Atrás / Cancelar / Siguiente|Crear
//     (pasado al form-dialog via [customFooter] TemplateRef, no via
//     [stlDialogFooter] content projection — el contentChildren de
//     form-dialog no encuentra proyecciones anidadas)
//   - body = wizard-steps + ng-content (donde el consumer proyecta los
//     fieldsets por step, controlados con [hidden]="currentStep() !== N")
//
// El consumer sigue siendo dueño del FormGroup y de la lógica de
// validación por step (típicamente: si la validación falla, marca
// touched en los required del step y no avanza). El dialog emite:
//   - (next)    — cuando el usuario pulsa Siguiente (en cualquier paso
//                 que no sea el último). El consumer decide si avanza.
//   - (previous) — cuando pulsa Atrás. Siempre avanza.
//   - (submit)  — cuando pulsa Crear (último paso). El consumer ejecuta
//                 el submit del FormGroup.
//   - (cancel)  — cuando pulsa Cancelar o la X del header.
//   - (openChange) — backdrop / ESC / close.
// =============================================================================

@Component({
  selector: 'stl-wizard-form-dialog',
  imports: [FormDialogComponent, WizardStepsComponent, IconComponent],
  templateUrl: './wizard-form-dialog.component.html',
  styleUrl: './wizard-form-dialog.component.scss',
})
export class WizardFormDialogComponent {
  readonly open = input(false);
  readonly title = input('');
  readonly steps = input<ReadonlyArray<WizardStep>>([]);
  readonly currentStep = input(0);
  readonly submitting = input(false);
  readonly errorMessage = input<string | null>(null);
  readonly formId = input('');
  readonly submitLabel = input('Guardar');
  readonly cancelLabel = input('Cancelar');

  readonly openChange = output<boolean>();
  readonly cancel = output<void>();
  readonly next = output<void>();
  readonly previous = output<void>();
  readonly submit = output<void>();

  @ViewChild('footerTpl', { static: true })
  protected footerTpl!: TemplateRef<unknown>;

  protected readonly isFirstStep = computed(() => this.currentStep() === 0);
  protected readonly isLastStep = computed(
    () => this.steps().length > 0 && this.currentStep() === this.steps().length - 1,
  );

  protected onPrevious(): void {
    if (this.isFirstStep()) return;
    this.previous.emit();
  }

  protected onNext(): void {
    if (this.isLastStep()) return;
    this.next.emit();
  }

  protected onSubmit(): void {
    this.submit.emit();
  }
}
