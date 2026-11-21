import { Component, computed, inject } from '@angular/core';
import { RouterLink } from '@angular/router';

import { Permission, Role } from '@core/auth/permissions';
import { ProfileService } from '@core/session/profile.service';
import { SessionService } from '@core/session/session.service';
import { TeacherPanelComponent } from '@features/dashboard/teacher-panel/teacher-panel.component';
import { IconComponent } from '@shared/icon/icon.component';
import type { IconName } from '@shared/icon/icon.registry';

// =============================================================================
// DashboardHomeComponent
// =============================================================================
// Landing post-login. Sustituye al antiguo '/identity' (que era un
// placeholder). Muestra un saludo personalizado y una rejilla de
// accesos directos a los modulos visibles para el rol del usuario.
// El saludo usa el `first_names` real del perfil (`/auth/current`, vía
// ProfileService) y degrada al alias del JWT si el perfil aún no llegó.
// =============================================================================

interface Shortcut {
  readonly path: string;
  readonly title: string;
  readonly description: string;
  readonly icon: IconName;
  readonly required: readonly Permission[];
}

const SHORTCUTS: readonly Shortcut[] = [
  {
    path: '/academic-calendar',
    title: 'Calendario académico',
    description: 'Años, lapsos y niveles escolares.',
    icon: 'calendar_month',
    required: [Permission.AcademicCalendarRead],
  },
  {
    path: '/directory',
    title: 'Directorio',
    description: 'Personas, empleados, estudiantes y representantes.',
    icon: 'groups',
    required: [Permission.PersonRead],
  },
  {
    path: '/enrollment',
    title: 'Matrícula',
    description: 'Inscripciones y seguimiento por periodo.',
    icon: 'how_to_reg',
    required: [Permission.SubjectRead],
  },
  {
    path: '/scheduling',
    title: 'Horario',
    description: 'Aulas y bloques horarios.',
    icon: 'schedule',
    required: [Permission.ScheduleRead],
  },
  {
    path: '/grading',
    title: 'Calificaciones',
    description: 'Evaluaciones y registro de notas.',
    icon: 'grade',
    required: [Permission.GradeRead],
  },
  {
    path: '/identity/account',
    title: 'Mi cuenta',
    description: 'Información de tu sesión y tu rol.',
    icon: 'manage_accounts',
    required: [Permission.UserRead],
  },
];

@Component({
  selector: 'stl-dashboard-home',
  imports: [RouterLink, TeacherPanelComponent, IconComponent],
  templateUrl: './home.component.html',
  styleUrl: './home.component.scss',
})
export class HomeComponent {
  private readonly session = inject(SessionService);
  private readonly profileService = inject(ProfileService);

  protected readonly user = this.session.user;
  protected readonly isTeacher = computed(() => this.session.role() === Role.Teacher);

  /** Saludo con el nombre real de la persona; degrada al alias del JWT. */
  protected readonly greeting = computed(() => {
    const profileFirst = this.profileService.profile()?.first_names?.trim().split(/\s+/)[0] ?? '';
    const alias =
      this.user()?.username?.split(/[._-]/)[0] ?? this.user()?.email?.split('@')[0] ?? '';
    const first = profileFirst || alias;
    if (first.length === 0) {
      return 'Hola';
    }
    return `Hola, ${first.charAt(0).toUpperCase()}${first.slice(1)}`;
  });

  protected readonly shortcuts = computed(() =>
    SHORTCUTS.filter((s) => this.session.hasAnyPermission(s.required)),
  );
}