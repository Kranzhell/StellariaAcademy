import { Component, computed, inject, signal } from '@angular/core';
import { Router, RouterLink, RouterLinkActive, RouterOutlet } from '@angular/router';
import { CdkMenu, CdkMenuItem, CdkMenuTrigger } from '@angular/cdk/menu';

import { Permission, Role, roleLabel } from '@core/auth/permissions';
import { SessionService } from '@core/session/session.service';
import { AvatarPillComponent } from '@shared/avatar-pill/avatar-pill.component';
import { BottomSheetComponent } from '@shared/bottom-sheet/bottom-sheet.component';
import { IconComponent } from '@shared/icon/icon.component';
import { IconName } from '@shared/icon/icon.registry';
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
  readonly icon: IconName;
  readonly required: readonly Permission[];
  /** Roles que ven el enlace; ausente = todos los autenticados. */
  readonly roles?: readonly Role[];
}

const GLOBAL_ROLES: readonly Role[] = [Role.Director, Role.Coordinator, Role.Administrative];

const NAV_ITEMS: readonly NavItem[] = [
  {
    path: '/dashboard',
    label: 'Panel',
    icon: 'space_dashboard',
    required: [],
  },
  {
    path: '/academic-calendar',
    label: 'Calendario',
    icon: 'calendar_month',
    required: [Permission.AcademicCalendarRead],
    roles: [Role.Director, Role.Coordinator],
  },
  {
    path: '/directory',
    label: 'Directorio',
    icon: 'groups',
    required: [Permission.PersonRead],
    roles: GLOBAL_ROLES,
  },
  {
    path: '/enrollment',
    label: 'Matrícula',
    icon: 'how_to_reg',
    required: [Permission.SubjectRead],
    roles: GLOBAL_ROLES,
  },
  {
    path: '/enrollment/enrollments',
    label: 'Mi Curso / Estudiantes',
    icon: 'groups',
    required: [Permission.EnrollmentRead],
    roles: [Role.Teacher],
  },
  {
    path: '/scheduling',
    label: 'Horario',
    icon: 'schedule',
    required: [Permission.ScheduleRead],
    roles: GLOBAL_ROLES,
  },
  {
    path: '/scheduling/schedule-slots',
    label: 'Mi Horario',
    icon: 'calendar_month',
    required: [Permission.ScheduleRead],
    roles: [Role.Teacher],
  },
  {
    path: '/grading',
    label: 'Calificaciones',
    icon: 'grade',
    required: [Permission.GradeRead],
    roles: GLOBAL_ROLES,
  },
  {
    path: '/grading/gradebook',
    label: 'Planilla de Notas',
    icon: 'table_rows',
    required: [Permission.GradeRead],
    roles: [Role.Teacher],
  },
  {
    path: '/grading/report-card',
    label: 'Boletines',
    icon: 'description',
    required: [Permission.GradeRead],
    roles: [...GLOBAL_ROLES, Role.Teacher],
  },
  {
    path: '/settings/school-profile',
    label: 'Identidad',
    icon: 'school',
    required: [Permission.SchoolProfileManage],
    roles: [Role.Director],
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
    IconComponent,
    ToastContainerComponent,
  ],
  templateUrl: './shell.component.html',
  styleUrl: './shell.component.scss',
})
export class ShellComponent {
  private readonly session = inject(SessionService);
  private readonly router = inject(Router);

  protected readonly mobileNavOpen = signal(false);

  protected readonly navItems = computed(() => {
    const role = this.session.role();
    return NAV_ITEMS.filter(
      (item) =>
        (!item.roles || (role !== null && item.roles.includes(role))) &&
        (item.required.length === 0 || this.session.hasAnyPermission(item.required)),
    );
  });

  protected readonly currentUser = this.session.user;
  protected readonly expiresAt = this.session.expiresAt;
  protected readonly roleLabel = roleLabel;

  logout(): void {
    this.session.clear();
    void this.router.navigate(['/identity/login']);
  }

  closeMobileNav(): void {
    this.mobileNavOpen.set(false);
  }
}