import {
  Component,
  ElementRef,
  HostListener,
  computed,
  contentChildren,
  effect,
  inject,
  input,
  output,
  viewChild,
} from '@angular/core';

import { OverlayHostService } from '@shared/overlay-host/overlay-host.service';

// =============================================================================
// FormDialogComponent
// =============================================================================
// Wrapper reutilizable sobre <dialog> para los formularios de creación y
// edición. El consumidor proyecta el form via ng-content; el dialog expone
// header + footer (submit + cancel) y delega la acción de submit al
// <form> del consumidor usando el atributo `form="<formId>"` (HTML
// nativo, sin event bus ni template refs).
//
// Visibilidad controlada por `[open]` (signal input) + `(openChange)`
// (signal output) para integrarse con signals del consumidor. El dialog
// se cierra con backdrop click, ESC, o emitiendo `(cancel)` desde el
// footer. La sincronía open <-> dialog nativo se hace con un effect
// que reacciona al signal `open`.
//
// Mientras el dialog está abierto, OverlayHostService reubica
// `.cdk-overlay-container` dentro del <dialog> nativo para que los
// popovers CDK proyectados (p. ej. <stl-date-input>) vivan en el mismo
// top-layer del modal y escapen al overflow del body.
//
// Footer slot: el consumidor puede proyectar un `<ng-container
// stlDialogFooter>` para reemplazar el footer default (Cancel + Submit)
// por su propio contenido (e.g. navegación de wizard). Si no proyecta
// nada, el dialog renderiza el footer default.
// =============================================================================

@Component({
  selector: 'stl-form-dialog',
  imports: [],
  templateUrl: './form-dialog.component.html',
  styleUrl: './form-dialog.component.scss',
})
export class FormDialogComponent {
  readonly open = input(false);
  readonly title = input('');
  readonly submitLabel = input('Guardar');
  readonly cancelLabel = input('Cancelar');
  readonly submitting = input(false);
  readonly errorMessage = input<string | null>(null);
  /** Id del <form> proyectado. El botón submit usa `form="<formId>"`. */
  readonly formId = input('');

  readonly openChange = output<boolean>();
  readonly cancel = output<void>();

  private readonly dialogRef = viewChild<ElementRef<HTMLDialogElement>>('dialog');
  private readonly projectedFooter = contentChildren<ElementRef>('[stlDialogFooter]');
  protected readonly hasCustomFooter = computed(() => this.projectedFooter().length > 0);
  private readonly overlayHost = inject(OverlayHostService);

  constructor() {
    // Sincroniza el flag `open` con el <dialog> nativo. El effect se
    // re-ejecuta cuando cambia `open` o cuando `dialogRef` queda
    // disponible tras el view init.
    effect(() => {
      const isOpen = this.open();
      const dialog = this.dialogRef()?.nativeElement;
      if (!dialog) return;
      if (isOpen && !dialog.open) {
        dialog.showModal();
        this.overlayHost.attachTo(dialog);
      } else if (!isOpen && dialog.open) {
        this.overlayHost.restore();
        dialog.close();
      }
    });
  }

  /** Cierre nativo (ESC). Emite openChange(false) para sincronizar al padre. */
  @HostListener('close')
  protected onNativeClose(): void {
    if (this.open()) {
      this.openChange.emit(false);
    }
  }

  /** Click en el dialog (backdrop). Cierra; clicks en el contenido no. */
  @HostListener('click', ['$event'])
  protected onBackdropClick(event: MouseEvent): void {
    if (event.target === this.dialogRef()?.nativeElement) {
      this.emitCancel();
    }
  }

  protected onCancelClick(): void {
    this.emitCancel();
  }

  private emitCancel(): void {
    this.cancel.emit();
    if (this.open()) {
      this.openChange.emit(false);
    }
  }
}
