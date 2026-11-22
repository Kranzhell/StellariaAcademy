import { DOCUMENT } from '@angular/common';
import { ConnectedPosition, OverlayModule } from '@angular/cdk/overlay';
import { ChangeDetectionStrategy, Component, ElementRef, inject, input, output, signal, viewChild } from '@angular/core';

import { IconComponent } from '@shared/icon/icon.component';

// =============================================================================
// GradeCellMenuComponent — selector inline de notas EBRA / progreso
// =============================================================================
// El popover se renderiza con CDK Overlay (contenedor cdK global) para no
// quedar recortado por el `overflow-x-auto` de la tabla de la Planilla.
// Teclado: flechas recorren las opciones, Enter/Espacio seleccionan, Escape
// cierra y devuelve el foco a la celda. Reintentos por celda sin perder el
// valor anterior.
// =============================================================================

export interface GradeMenuOption {
  readonly value: string;
  readonly label: string;
  /** Clase `.stl-badge--*` canónica del Design System. */
  readonly badgeClass: string;
}

let nextMenuId = 0;

@Component({
  selector: 'stl-grade-cell-menu',
  imports: [OverlayModule, IconComponent],
  changeDetection: ChangeDetectionStrategy.OnPush,
  templateUrl: './grade-cell-menu.component.html',
  styleUrl: './grade-cell-menu.component.scss',
})
export class GradeCellMenuComponent {
  private readonly document = inject(DOCUMENT);

  readonly options = input.required<readonly GradeMenuOption[]>();
  readonly value = input('');
  readonly saving = input(false);
  readonly error = input<string | null>(null);
  readonly ariaLabel = input('Nota');
  readonly dataTestId = input('');
  /** Solo se ofrece «Anular nota» cuando hay una nota vigente y permiso. */
  readonly canVoid = input(false);

  readonly selected = output<string>();
  readonly retry = output<void>();
  /** Anulación confirmada en el diálogo de la Planilla. */
  readonly voidGrade = output<void>();

  protected readonly open = signal(false);
  private readonly origin = viewChild.required<ElementRef<HTMLButtonElement>>('origin');
  protected readonly menuId = `stl-cell-menu-${++nextMenuId}`;

  protected readonly positions: ConnectedPosition[] = [
    { originX: 'start', originY: 'bottom', overlayX: 'start', overlayY: 'top', offsetY: 4 },
    { originX: 'start', originY: 'top', overlayX: 'start', overlayY: 'bottom', offsetY: -4 },
  ];

  /** Pill de la celda con el tono de la opción activa. */
  protected get currentBadgeClass(): string {
    const option = this.options().find((item) => item.value === this.value());
    return option?.badgeClass ?? 'stl-badge--status-draft';
  }

  protected get currentLabel(): string {
    return this.options().find((item) => item.value === this.value())?.label ?? '—';
  }

  protected toggle(): void {
    if (this.open()) {
      this.close();
      return;
    }
    this.open.set(true);
    // Foco en la opción seleccionada (o en la primera) tras renderizar el overlay.
    setTimeout(() => {
      const menu = this.document.getElementById(this.menuId);
      const options = Array.from(menu?.querySelectorAll<HTMLElement>('[role="option"]') ?? []);
      const current = options.find((item) => item.getAttribute('aria-selected') === 'true');
      (current ?? options[0])?.focus();
    });
  }

  protected close(): void {
    if (!this.open()) return;
    this.open.set(false);
    this.origin().nativeElement.focus();
  }

  protected choose(value: string): void {
    this.open.set(false);
    this.origin().nativeElement.focus();
    this.selected.emit(value);
  }

  /** La opción destructiva no cambia el valor: delega en la Planilla. */
  protected voidSelected(): void {
    this.open.set(false);
    this.origin().nativeElement.focus();
    this.voidGrade.emit();
  }

  protected onKeydown(event: KeyboardEvent): void {
    const list = event.currentTarget as HTMLElement;
    const options = Array.from(list.querySelectorAll<HTMLElement>('[role="option"]'));
    const index = options.indexOf(this.document.activeElement as HTMLElement);

    if (event.key === 'ArrowDown') {
      event.preventDefault();
      options[(index + 1) % options.length]?.focus();
    } else if (event.key === 'ArrowUp') {
      event.preventDefault();
      options[(index - 1 + options.length) % options.length]?.focus();
    } else if (event.key === 'Escape') {
      event.preventDefault();
      this.close();
    } else if (event.key === 'Tab') {
      this.open.set(false);
    }
  }
}
