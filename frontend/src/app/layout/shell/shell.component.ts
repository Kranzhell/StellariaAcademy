import { Component, computed, inject, signal } from '@angular/core';
import { Router, RouterLink, RouterLinkActive, RouterOutlet } from '@angular/router';
import { CdkMenu, CdkMenuItem, CdkMenuTrigger } from '@angular/cdk/menu';

import { Permission } from '@core/auth/permissions';
import { SessionService } from '@core/session/session.service';
import { AvatarPillComponent } from '@shared/avatar-pill/avatar-pill.component';
import { BottomSheetComponent } from '@shared/bottom-sheet/bottom-sheet.component';
import { ToastContainerComponent } from '@shared/toast/toast-container.component';
import { WordmarkComponent } from '@shared/wordmark/wordmark.component';

// =============================================================================
// ShellComponent
// =============================================================================
// Layout principal autenticado. Header sticky con wordmark SVG (marca
// Stellaria), nav horizontal en desktop y bottom sheet en mobile,
// avatar pill del usuario con tooltip de expiracion y menu
// desplegable (CdkMenu) con logout. La pagina se monta en <router-outlet />
// dentro de <main>.
// =============================================================================

interface NavItem {
  readonly path: string;
  readonly label: string;
  readonly icon: string;
  readonly required: readonly Permission[];
}

const NAV_ITEMS: readonly NavItem[] = [
  {
    path: '/dashboard',
    label: 'Panel',
    icon: 'space_dashboard',
    required: [Permission.UserRead],
  },
  {
    path: '/academic-calendar',
    label: 'Calendario',
    icon: 'calendar_month',
    required: [Permission.AcademicCalendarRead],
  },
  {
    path: '/directory',
    label: 'Directorio',
    icon: 'groups',
    required: [Permission.PersonRead],
  },
  {
    path: '/teacher',
    label: 'Docentes',
    icon: 'school',
    required: [Permission.EmployeeRead],
  },
  {
    path: '/enrollment',
    label: 'Matrícula',
    icon: 'how_to_reg',
    required: [Permission.SubjectRead],
  },
  {
    path: '/scheduling',
    label: 'Horario',
    icon: 'schedule',
    required: [Permission.ScheduleRead],
  },
  {
    path: '/grading',
    label: 'Calificaciones',
    icon: 'grade',
    required: [Permission.GradeRead],
  },
];

@Component({
  selector: 'stl-shell',
  imports: [
    RouterLink,
    RouterLinkActive,
    RouterOutlet,
    CdkMenuTrigger,
    CdkMenu,
    CdkMenuItem,
    WordmarkComponent,
    AvatarPillComponent,
    BottomSheetComponent,
    ToastContainerComponent,
  ],
  templateUrl: './shell.component.html',
  styleUrl: './shell.component.scss',
})
export class ShellComponent {
  private readonly session = inject(SessionService);
  private readonly router = inject(Router);

  protected readonly mobileNavOpen = signal(false);

  protected readonly navItems = computed(() =>
    NAV_ITEMS.filter((item) => this.session.hasAnyPermission(item.required)),
  );

  protected readonly currentUser = this.session.user;
  protected readonly expiresAt = this.session.expiresAt;

  logout(): void {
    this.session.clear();
    void this.router.navigate(['/identity/login']);
  }

  closeMobileNav(): void {
    this.mobileNavOpen.set(false);
  }
}