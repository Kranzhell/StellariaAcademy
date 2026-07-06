import { Component, computed, inject } from '@angular/core';
import { Router, RouterLink, RouterLinkActive, RouterOutlet } from '@angular/router';
import { MatButtonModule } from '@angular/material/button';
import { MatIconModule } from '@angular/material/icon';
import { MatMenuModule } from '@angular/material/menu';
import { MatToolbarModule } from '@angular/material/toolbar';

import { Permission } from '@core/auth/permissions';
import { SessionService } from '@core/session/session.service';

interface NavItem {
  readonly path: string;
  readonly label: string;
  readonly icon: string;
  readonly required: readonly Permission[];
}

const NAV_ITEMS: readonly NavItem[] = [
  {
    path: '/identity',
    label: 'Identidad',
    icon: 'badge',
    required: [Permission.UserRead],
  },
  {
    path: '/teacher',
    label: 'Docentes',
    icon: 'school',
    required: [Permission.EmployeeRead],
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
    MatButtonModule,
    MatIconModule,
    MatMenuModule,
    MatToolbarModule,
  ],
  templateUrl: './shell.component.html',
  styleUrl: './shell.component.scss',
})
export class ShellComponent {
  private readonly session = inject(SessionService);
  private readonly router = inject(Router);

  protected readonly navItems = computed(() =>
    NAV_ITEMS.filter((item) => this.session.hasAnyPermission(item.required)),
  );

  protected readonly currentUser = this.session.user;

  logout(): void {
    this.session.clear();
    void this.router.navigate(['/identity/login']);
  }
}
