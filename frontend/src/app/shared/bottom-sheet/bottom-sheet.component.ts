import { Component, EventEmitter, Input, Output } from '@angular/core';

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
//   - Cuando [open] pasa a true, el sheet aparece con slide-up + fade-in.
//   - Backdrop cubre toda la pantalla; tap lo cierra (emite 'closed').
//   - Boton X arriba a la derecha tambien cierra.
//   - Trae estilos para .cdk-overlay-backdrop / .cdk-overlay-pane desde
//     styles.css (la base ya existe para CdkMenu).
//
// Reutilizable: si surge un segundo uso (comandos mobile, filtros), se
// importara este mismo componente sin duplicar logica.
// =============================================================================

@Component({
  selector: 'stl-bottom-sheet',
  imports: [],
  templateUrl: './bottom-sheet.component.html',
  styleUrl: './bottom-sheet.component.scss',
})
export class BottomSheetComponent {
  @Input({ required: true }) open = false;
  @Input() title?: string;
  @Output() closed = new EventEmitter<void>();
}