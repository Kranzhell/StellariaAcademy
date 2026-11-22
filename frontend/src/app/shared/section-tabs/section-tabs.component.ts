/* Hallmark · component: section-tabs · genre: editorial · theme: Stellaria
 * states: default · hovered · active · focus-visible
 * contrast: pass
 * Pestañas de sección compartidas: navegación contextual entre vistas hermanas
 * (Directorio, Matrícula, Calendario y Horarios). Presentacional: solo refleja
 * la ruta activa; no emite eventos ni conoce el dominio.
 */
import { ChangeDetectorRef, Component, inject, input } from '@angular/core';
import { takeUntilDestroyed } from '@angular/core/rxjs-interop';
import { NavigationEnd, Router, RouterLink } from '@angular/router';
import { filter } from 'rxjs';

// =============================================================================
// SectionTabsComponent
// =============================================================================
// Un `<nav>` accesible con un enlace por sección. La pestaña activa se deriva
// de la ruta actual con coincidencia por prefijo, de modo que sigue marcada
// en rutas hijas (p. ej. `/directory/students/new`).
// =============================================================================

export interface SectionTabItem {
  readonly label: string;
  readonly route: string;
}

@Component({
  selector: 'stl-section-tabs',
  imports: [RouterLink],
  templateUrl: './section-tabs.component.html',
  styleUrl: './section-tabs.component.scss',
})
export class SectionTabsComponent {
  private readonly router = inject(Router);
  private readonly cdr = inject(ChangeDetectorRef);

  readonly items = input<readonly SectionTabItem[]>([]);
  readonly ariaLabel = input.required<string>();

  constructor() {
    // `router.url` no es reactivo: al terminar cada navegación marcamos la
    // vista como sucia para recalcular la pestaña activa (también en zoneless).
    this.router.events
      .pipe(
        filter((event): event is NavigationEnd => event instanceof NavigationEnd),
        takeUntilDestroyed(),
      )
      .subscribe(() => this.cdr.markForCheck());
  }

  /** Comparación por prefijo: la pestaña permanece activa en rutas hijas. */
  protected isActive(route: string): boolean {
    const url = (this.router.url.split('?')[0] ?? '').split('#')[0] ?? '';
    return url === route || url.startsWith(`${route}/`);
  }

  protected tabClasses(route: string): string {
    const base =
      'px-3 py-1.5 rounded-full transition-colors focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-(--stl-focus-ring)';
    return this.isActive(route)
      ? `${base} bg-(--stl-info-bg) text-(--stl-info) font-medium`
      : `${base} text-(--stl-ink-muted) hover:bg-(--stl-sunken)`;
  }
}
