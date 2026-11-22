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
    this.router.events
      .pipe(
        filter((event): event is NavigationEnd => event instanceof NavigationEnd),
        takeUntilDestroyed(),
      )
      .subscribe((event) => {
        this.currentUrl.set(event.urlAfterRedirects);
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

  /** El estado del acordeón comparte el conjunto de grupos, con prefijo de ítem. */
  protected itemExpanded(item: NavLeaf): boolean {
    return this.collapsed() || !item.expandable || this.expandedGroups().has(`item:${item.path}`);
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
    const next = !this.collapsed();
    this.collapsed.set(next);
    try {
      this.document.defaultView?.localStorage.setItem(COLLAPSED_KEY, next ? '1' : '0');
    } catch {
      // Almacenamiento bloqueado: la preferencia vive solo en esta sesión.
    }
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

  private readCollapsed(): boolean {
    try {
      return this.document.defaultView?.localStorage.getItem(COLLAPSED_KEY) === '1';
    } catch {
      return false;
    }
  }
}
