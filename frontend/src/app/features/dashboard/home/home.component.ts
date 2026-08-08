import { Component, computed, inject } from '@angular/core';
import { RouterLink } from '@angular/router';

import { Permission, Role } from '@core/auth/permissions';
import { SessionService } from '@core/session/session.service';

// =============================================================================
// DashboardHomeComponent
// =============================================================================
// Landing post-login. Sustituye al antiguo '/identity' (que era un
// placeholder). Muestra un saludo personalizado y una rejilla de
// accesos directos a los modulos visibles para el rol del usuario.
// El saludo deriva la primera palabra del local-part del email como
// 'nombre' amigable; cuando llegue el CRUD de usuarios se usara el
// first_names real de la persona asociada al empleado.
// =============================================================================

interface Shortcut {
  readonly path: string;
  readonly title: string;
  readonly description: string;
  readonly icon: string;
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
    path: '/teacher',
    title: 'Docentes',
    description: 'Asignaturas, cursos y asignaciones.',
    icon: 'school',
    required: [Permission.EmployeeRead],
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
    description: 'Aulas y bloques horarios por curso.',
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

const ROLE_LABELS: Record<Role, string> = {
  [Role.Director]: 'Director',
  [Role.Coordinator]: 'Coordinador',
  [Role.Administrative]: 'Administrativo',
  [Role.Teacher]: 'Docente',
};

@Component({
  selector: 'stl-dashboard-home',
  imports: [RouterLink],
  templateUrl: './home.component.html',
  styleUrl: './home.component.scss',
})
export class HomeComponent {
  private readonly session = inject(SessionService);

  protected readonly user = this.session.user;

  protected readonly greeting = computed(() => {
    const email = this.user()?.email ?? '';
    const local = email.split('@')[0] ?? '';
    const first = local.split(/[._-]/)[0] ?? '';
    if (first.length === 0) {
      return 'Hola';
    }
    return `Hola, ${first.charAt(0).toUpperCase()}${first.slice(1)}`;
  });

  protected readonly roleLabel = computed(() => {
    const role = this.user()?.role;
    return role ? ROLE_LABELS[role] : '';
  });

  protected readonly shortcuts = computed(() =>
    SHORTCUTS.filter((s) => this.session.hasAnyPermission(s.required)),
  );
}