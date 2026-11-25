import { DOCUMENT } from '@angular/common';
import { A11yModule } from '@angular/cdk/a11y';
import { CdkMenu, CdkMenuItem, CdkMenuTrigger } from '@angular/cdk/menu';
import { Component, computed, inject, signal } from '@angular/core';
import { takeUntilDestroyed, toSignal } from '@angular/core/rxjs-interop';
import {
  NavigationEnd,
  Router,
  RouterLink,
  RouterLinkActive,
  RouterOutlet,
} from '@angular/router';
import { NgTemplateOutlet } from '@angular/common';
import { filter } from 'rxjs';

import { roleLabel } from '@core/auth/permissions';
import { SchoolBrandService } from '@core/nav/school-brand.service';
import { SessionService } from '@core/session/session.service';
import { GradingScopeService } from '@features/grading/grading-scope.service';
import { AvatarPillComponent } from '@shared/avatar-pill/avatar-pill.component';
import { IconComponent } from '@shared/icon/icon.component';
import { ToastContainerComponent } from '@shared/toast/toast-container.component';
import { ThemeToggleComponent } from '@shared/theme-toggle/theme-toggle.component';
import { WordmarkComponent } from '@shared/wordmark/wordmark.component';

import {
  NavGroup,
  NavLeaf,
  breadcrumbFor,
  isFullBleedRoute,
  navGroupsFor,
} from './shell-nav.config';

// =============================================================================
// ShellComponent — 01 · Layout & Components (Bloque 2)
// =============================================================================
// Sidebar izquierdo colapsable (240 px ↔ 64 px rail), topbar de 56 px con
// breadcrumb/theme-toggle/perfil y drawer accesible en móvil. La navegación
// se deriva del rol, los permisos reales y `isHomeroom` (Docente Guía).
// =============================================================================

const COLLAPSED_KEY = 'stl-sidebar-collapsed';

@Component({
  selector: 'stl-shell',
  imports: [
    A11yModule,
    NgTemplateOutlet,
    RouterLink,
    RouterLinkActive,
    RouterOutlet,
    CdkMenuTrigger,
    CdkMenu,
    CdkMenuItem,
    WordmarkComponent,
    AvatarPillComponent,
    IconComponent,
    ToastContainerComponent,
    ThemeToggleComponent,
  ],
  templateUrl: './shell.component.html',
  styleUrls: [
    './shell.component.scss',
    './shell-topbar.component.scss',
    './shell-drawer.component.scss',
  ],
})
export class ShellComponent {
  private readonly session = inject(SessionService);
  private readonly router = inject(Router);
  private readonly scope = inject(GradingScopeService);
  private readonly brandService = inject(SchoolBrandService);
  private readonly document = inject(DOCUMENT);

  /** Preferencia persistida; la Sesión no se toca. */
  protected readonly collapsed = signal(this.readCollapsed());
  protected readonly drawerOpen = signal(false);
  protected readonly expandedGroups = signal<ReadonlySet<string>>(new Set(['calificaciones']));
  protected readonly logoFailed = signal(false);
  protected readonly currentUrl = signal(this.router.url);

  protected readonly brand = toSignal(this.brandService.brand$, {
    initialValue: { name: 'Stellaria Academy', logoUrl: null },
  });

  constructor() {
    // Al entrar (y solo cuando cambia la ruta) se abre el acordeón que contiene
    // la ruta activa; el plegado manual posterior nunca se fuerza.
    this.expandActiveItems(this.router.url);
    this.router.events
      .pipe(
        filter((event): event is NavigationEnd => event instanceof NavigationEnd),
        takeUntilDestroyed(),
      )
      .subscribe((event) => {
        this.currentUrl.set(event.urlAfterRedirects);
        this.expandActiveItems(event.urlAfterRedirects);
        // Cierre automático del drawer al navegar (higiene móvil).
        this.drawerOpen.set(false);
      });
  }

  protected readonly currentUser = this.session.user;
  protected readonly expiresAt = this.session.expiresAt;
  protected readonly roleLabel = roleLabel;

  protected readonly breadcrumb = computed(() => breadcrumbFor(this.currentUrl(), this.session.role()));
  protected readonly fullBleed = computed(() => isFullBleedRoute(this.currentUrl()));

  /** El profesor sin `is_homeroom` ve el menú de especialista. */
  protected readonly navGroups = computed((): readonly NavGroup[] => {
    const role = this.session.role();
    const groups = navGroupsFor(role, this.scope.isHomeroom());
    return groups
      .map((group) => ({
        ...group,
        items: group.items
          .filter((item) => this.canShow(item))
          .map((item) =>
            item.children
              ? { ...item, children: item.children.filter((child) => this.canShow(child)) }
              : item,
          ),
      }))
      .filter((group) => group.items.length > 0);
  });

  protected canShow(item: NavLeaf): boolean {
    return !item.required || this.session.hasAnyPermission([...item.required]);
  }

  protected groupExpanded(group: NavGroup): boolean {
    return this.collapsed() || !group.expandable || this.expandedGroups().has(group.id);
  }

  /**
   * El drawer es independiente del rail: aunque el sidebar esté colapsado en
   * `localStorage`, sus acordeones conservan su propio estado de expansión.
   */
  protected isGroupExpanded(scope: string, group: NavGroup): boolean {
    return scope === 'drawer'
      ? !group.expandable || this.expandedGroups().has(group.id)
      : this.groupExpanded(group);
  }

  protected groupHeaderExpandable(scope: string): boolean {
    return scope === 'drawer' || !this.collapsed();
  }

  /** El estado del acordeón comparte el conjunto de grupos, con prefijo de ítem. */
  protected itemExpanded(item: NavLeaf): boolean {
    return this.expandedGroups().has(`item:${item.path}`);
  }

  /** En el rail se ocultan los hijos; en el drawer dependen solo del acordeón. */
  protected itemChildrenVisible(scope: string, item: NavLeaf): boolean {
    return this.itemExpanded(item) && (scope === 'drawer' || !this.collapsed());
  }

  protected itemHasActiveChild(item: NavLeaf): boolean {
    if (!item.children?.length) return false;
    const url = this.currentUrl();
    return item.children.some((child) => this.pathMatches(url, child.path));
  }

  /** IDs únicos por ámbito: la misma plantilla se monta en sidebar y drawer. */
  protected itemChildrenId(scope: string, item: NavLeaf): string {
    const slug = item.path.replace(/[^a-zA-Z0-9]+/g, '-').replace(/^-|-$/g, '');
    return `stl-nav-${scope}-item-${slug}`;
  }

  protected toggleItem(item: NavLeaf): void {
    const key = `item:${item.path}`;
    this.expandedGroups.update((current) => {
      const next = new Set(current);
      if (next.has(key)) {
        next.delete(key);
      } else {
        next.add(key);
      }
      return next;
    });
  }

  /**
   * El encabezado nunca navega. En el rail despliega el sidebar y abre el
   * grupo; con el sidebar abierto alterna el acordeón con normalidad.
   */
  protected onAccordionClick(item: NavLeaf): void {
    if (this.collapsed()) {
      this.setCollapsed(false);
      this.expandItem(item);
      return;
    }
    this.toggleItem(item);
  }

  protected toggleGroup(id: string): void {
    this.expandedGroups.update((current) => {
      const next = new Set(current);
      if (next.has(id)) {
        next.delete(id);
      } else {
        next.add(id);
      }
      return next;
    });
  }

  protected toggleCollapsed(): void {
    this.setCollapsed(!this.collapsed());
  }

  protected openMobileNav(): void {
    this.drawerOpen.set(true);
  }

  protected closeMobileNav(): void {
    this.drawerOpen.set(false);
  }

  protected trackGroup = (_: number, group: NavGroup): string => group.id;
  protected trackItem = (_: number, item: NavLeaf): string => item.path;

  logout(): void {
    this.session.clear();
    void this.router.navigate(['/identity/login']);
  }

  private setCollapsed(next: boolean): void {
    this.collapsed.set(next);
    try {
      this.document.defaultView?.localStorage.setItem(COLLAPSED_KEY, next ? '1' : '0');
    } catch {
      // Almacenamiento bloqueado: la preferencia vive solo en esta sesión.
    }
  }

  private expandItem(item: NavLeaf): void {
    const key = `item:${item.path}`;
    this.expandedGroups.update((current) => {
      if (current.has(key)) return current;
      const next = new Set(current);
      next.add(key);
      return next;
    });
  }

  /** Abre (sin plegar nunca) los acordeones que contienen la ruta activa. */
  private expandActiveItems(url: string): void {
    const keys: string[] = [];
    for (const group of this.navGroups()) {
      if (group.expandable && group.items.some((item) => this.pathMatches(url, item.path))) {
        keys.push(group.id);
      }
      for (const item of group.items) {
        if (!item.expandable || !item.children?.length) continue;
        const active =
          this.pathMatches(url, item.path) ||
          item.children.some((child) => this.pathMatches(url, child.path));
        if (active) keys.push(`item:${item.path}`);
      }
    }
    if (keys.length === 0) return;
    this.expandedGroups.update((current) => {
      if (keys.every((key) => current.has(key))) return current;
      const next = new Set(current);
      for (const key of keys) next.add(key);
      return next;
    });
  }

  private pathMatches(url: string, path: string): boolean {
    const clean = url.split(/[?#]/)[0] ?? '';
    return clean === path || clean.startsWith(`${path}/`);
  }

  private readCollapsed(): boolean {
    try {
      return this.document.defaultView?.localStorage.getItem(COLLAPSED_KEY) === '1';
    } catch {
      return false;
    }
  }
}
