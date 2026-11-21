import { Component, EventEmitter, HostListener, Input, OnDestroy, Output } from '@angular/core';
import { IconComponent } from '@shared/icon/icon.component';

// =============================================================================
// BottomSheetComponent
// =============================================================================
// Panel deslizante desde abajo con backdrop semitransparente. Pensado
// para menus mobile (nav del shell, futuros selectors) y cualquier
// accion que necesite mas espacio del que cabe en un menu desplegable.
//
// Uso:
//   <stl-bottom-sheet [open]="navOpen()" (closed)="navOpen.set(false)"
//                      title="Navegacion">
//     <ul>...</ul>
//   </stl-bottom-sheet>
//
// Comportamiento:
//   - Cuando [open] pasa a true, el sheet aparece con slide-up + fade-in y
//     bloquea el scroll del body.
//   - Backdrop cubre toda la pantalla; tap lo cierra (emite 'closed').
//   - Boton X arriba a la derecha tambien cierra.
//   - Escape cierra el panel (a11y de teclado).
//   - Trae estilos para .cdk-overlay-backdrop / .cdk-overlay-pane desde
//     styles.css (la base ya existe para CdkMenu).
//
// Reutilizable: si surge un segundo uso (comandos mobile, filtros), se
// importara este mismo componente sin duplicar logica.
// =============================================================================

@Component({
  selector: 'stl-bottom-sheet',
  imports: [IconComponent],
  templateUrl: './bottom-sheet.component.html',
  styleUrl: './bottom-sheet.component.scss',
})
export class BottomSheetComponent implements OnDestroy {
  private _open = false;

  @Input({ required: true })
  set open(value: boolean) {
    this._open = value;
    this.syncScrollLock();
  }
  get open(): boolean {
    return this._open;
  }

  @Input() title?: string;
  @Output() closed = new EventEmitter<void>();

  ngOnDestroy(): void {
    document.body.style.overflow = '';
  }

  @HostListener('document:keydown.escape')
  protected onEscape(): void {
    if (this._open) {
      this.closed.emit();
    }
  }

  private syncScrollLock(): void {
    document.body.style.overflow = this._open ? 'hidden' : '';
  }
}
