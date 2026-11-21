import {
  Component,
  ElementRef,
  HostListener,
  TemplateRef,
  computed,
  effect,
  inject,
  input,
  output,
  signal,
  viewChild,
} from '@angular/core';
import { NgTemplateOutlet } from '@angular/common';

import { OverlayHostService } from '@shared/overlay-host/overlay-host.service';
import { IconComponent } from '@shared/icon/icon.component';

// =============================================================================
// FormDialogComponent
// =============================================================================
// Wrapper reutilizable sobre <dialog> para los formularios de creación y
// edición. El consumidor proyecta el form via ng-content; el dialog expone
// header + footer (submit + cancel) y delega la acción de submit al
// <form> del consumidor usando el atributo `form="<formId>"` (HTML
// nativo, sin event bus ni template refs).
//
// Fallback defensivo: si el consumidor olvida `[formId]`, al abrir el dialog
// se resuelve el id del <form> proyectado y, si tampoco tiene id, el click del
// botón dispara `form.requestSubmit()`. Así un diálogo sin `[formId]` nunca
// queda inerte.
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
// Footer override: el consumer puede pasar `[customFooter]` como
// TemplateRef para reemplazar el footer default (Cancelar + Submit) por
// su propio contenido (p. ej. navegación de wizard). Si no se pasa, se
// renderiza el footer default.
// =============================================================================

@Component({
  selector: 'stl-form-dialog',
  imports: [NgTemplateOutlet, IconComponent],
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

  private readonly derivedFormId = signal('');
  /** Id efectivo: el declarado por el consumidor o el resuelto del DOM. */
  protected readonly effectiveFormId = computed(
    () => this.formId() || this.derivedFormId(),
  );

  readonly openChange = output<boolean>();
  readonly cancel = output<void>();

  private readonly dialogRef = viewChild<ElementRef<HTMLDialogElement>>('dialog');
  // Footer override via TemplateRef. Se prefiere TemplateRef sobre
  // `[stlDialogFooter]` content projection porque Angular's contentChildren
  // no encuentra proyecciones anidadas bajo wrappers (form, ng-container)
  // de forma fiable — patrón usado por directory y por <stl-wizard-form-dialog>.
  // Si se proyecta, oculta el footer default (Cancelar + Submit).
  readonly customFooter = input<TemplateRef<unknown> | null>(null);
  protected readonly hasCustomFooter = computed(() => this.customFooter() !== null);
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
        this.derivedFormId.set(dialog.querySelector('form')?.id ?? '');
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

  /** Fallback cuando el form proyectado no tiene id: envía programáticamente. */
  protected onSubmitClick(event: MouseEvent): void {
    if (this.effectiveFormId()) {
      return;
    }
    const form = this.dialogRef()?.nativeElement.querySelector('form');
    if (form) {
      event.preventDefault();
      form.requestSubmit();
    }
  }

  private emitCancel(): void {
    this.cancel.emit();
    if (this.open()) {
      this.openChange.emit(false);
    }
  }
}
