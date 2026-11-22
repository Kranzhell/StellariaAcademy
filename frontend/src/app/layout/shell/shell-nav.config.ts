import { Permission, Role } from '@core/auth/permissions';
import { IconName } from '@shared/icon/icon.registry';

// =============================================================================
// Navegación del Shell — 01 · Layout & Components (Bloque 2)
// =============================================================================
// Configuración declarativa de los grupos del sidebar/drawer. El Shell solo
// filtra por permisos reales y por `isHomeroom`; no hay ítems fantasma ni
// enlaces que luego fallan con 403 en el backend.
// =============================================================================

export interface NavLeaf {
  readonly path: string;
  readonly label: string;
  readonly icon: IconName;
  readonly required?: readonly Permission[];
  /** Coincidencia exacta (Panel y Resumen no deben quedar activos en subrutas). */
  readonly exact?: boolean;
  /** Acordeón: despliega `children` con un botón junto al enlace padre. */
  readonly expandable?: boolean;
  readonly children?: readonly NavLeaf[];
}

export interface NavGroup {
  readonly id: string;
  /** `null` = ítems sin cabecera de grupo (Panel). */
  readonly label: string | null;
  readonly items: readonly NavLeaf[];
  /** Grupo desplegable (Calificaciones en perfil global). */
  readonly expandable?: boolean;
}

const PANEL: NavLeaf = {
  path: '/dashboard',
  label: 'Panel',
  icon: 'space_dashboard',
  exact: true,
};

/**
 * Acordeón de Matrícula: cada destino exige su propio permiso de lectura para
 * que ningún rol (p. ej. Administración) siga un enlace que devuelve 403.
 */
const ENROLLMENT_NAV_ITEM: NavLeaf = {
  path: '/enrollment',
  label: 'Matrícula',
  icon: 'how_to_reg',
  required: [Permission.EnrollmentRead],
  expandable: true,
  children: [
    {
      path: '/enrollment/courses',
      label: 'Cursos',
      icon: 'school',
      required: [Permission.CourseRead],
    },
    {
      path: '/enrollment/subjects',
      label: 'Materias',
      icon: 'menu_book',
      required: [Permission.SubjectRead],
    },
    {
      path: '/enrollment/teacher-assignments',
      label: 'Asignaciones',
      icon: 'assignment_ind',
      required: [Permission.TeacherAssignmentRead],
    },
    {
      path: '/enrollment/enrollments',
      label: 'Matrículas',
      icon: 'how_to_reg',
      required: [Permission.EnrollmentRead],
    },
  ],
};

const GLOBAL_GROUPS: readonly NavGroup[] = [
  { id: 'main', label: null, items: [PANEL] },
  {
    id: 'academia',
    label: 'Academia',
    items: [
      {
        path: '/academic-calendar',
        label: 'Calendario',
        icon: 'calendar_month',
        required: [Permission.AcademicCalendarRead],
        expandable: true,
        children: [
          {
            path: '/academic-calendar/school-years',
            label: 'Años escolares',
            icon: 'calendar_month',
            required: [Permission.AcademicCalendarRead],
          },
          {
            path: '/academic-calendar/academic-levels',
            label: 'Niveles académicos',
            icon: 'school',
            required: [Permission.AcademicCalendarRead],
          },
        ],
      },
      ENROLLMENT_NAV_ITEM,
      {
        path: '/scheduling',
        label: 'Horario',
        icon: 'schedule',
        required: [Permission.ScheduleRead],
        expandable: true,
        children: [
          {
            path: '/scheduling/schedule-slots',
            label: 'Bloques horarios',
            icon: 'calendar_month',
            required: [Permission.ScheduleRead],
          },
          {
            path: '/scheduling/classrooms',
            label: 'Aulas',
            icon: 'meeting_room',
            required: [Permission.ClassroomRead],
          },
        ],
      },
    ],
  },
  {
    id: 'personas',
    label: 'Personas',
    items: [
      {
        path: '/directory',
        label: 'Directorio',
        icon: 'groups',
        required: [Permission.PersonRead],
        expandable: true,
        children: [
          {
            path: '/directory/students',
            label: 'Estudiantes',
            icon: 'school',
            required: [Permission.StudentRead],
          },
          {
            path: '/directory/employees',
            label: 'Empleados',
            icon: 'badge',
            required: [Permission.EmployeeRead],
          },
          {
            path: '/directory/guardians',
            label: 'Representantes',
            icon: 'family_restroom',
            required: [Permission.GuardianRead],
          },
        ],
      },
    ],
  },
  {
    id: 'calificaciones',
    label: 'Calificaciones',
    expandable: true,
    items: [
      {
        path: '/grading',
        label: 'Resumen',
        icon: 'summarize',
        required: [Permission.GradeRead],
        exact: true,
      },
      {
        path: '/grading/gradebook',
        label: 'Planilla',
        icon: 'table_rows',
        required: [Permission.GradeRead],
      },
      {
        path: '/grading/evaluations',
        label: 'Evaluaciones',
        icon: 'fact_check',
        required: [Permission.GradeRead],
      },
      {
        path: '/grading/term-results',
        label: 'Resultados por lapso',
        icon: 'task_alt',
        required: [Permission.GradeRead],
      },
      {
        path: '/grading/annual-results',
        label: 'Resultados anuales',
        icon: 'workspace_premium',
        required: [Permission.GradeRead],
      },
      {
        path: '/grading/report-card',
        label: 'Boletines',
        icon: 'description',
        required: [Permission.GradeRead],
      },
    ],
  },
  {
    id: 'sistema',
    label: 'Sistema',
    items: [
      {
        path: '/identity/users',
        label: 'Usuarios',
        icon: 'manage_accounts',
        required: [Permission.UserRead],
      },
      {
        path: '/settings/school-profile',
        label: 'Perfil escolar',
        icon: 'school',
        required: [Permission.SchoolProfileManage],
      },
    ],
  },
];

/** Docente Guía: ve su curso y los boletines de su sección. */
const TEACHER_HOMEROOM_GROUPS: readonly NavGroup[] = [
  { id: 'main', label: null, items: [PANEL] },
  {
    id: 'docencia',
    label: 'Docencia',
    items: [
      {
        path: '/enrollment/enrollments',
        label: 'Mi Curso',
        icon: 'groups',
        required: [Permission.EnrollmentRead],
      },
      {
        path: '/scheduling/schedule-slots',
        label: 'Mi Horario',
        icon: 'calendar_month',
        required: [Permission.ScheduleRead],
      },
    ],
  },
  {
    id: 'calificaciones',
    label: 'Calificaciones',
    items: [
      {
        path: '/grading/gradebook',
        label: 'Planilla de Notas',
        icon: 'table_rows',
        required: [Permission.GradeRead],
      },
      {
        path: '/grading/report-card',
        label: 'Boletines',
        icon: 'description',
        required: [Permission.GradeRead],
      },
    ],
  },
];

/** Docente Especialista: sin Mi Curso, sin Boletines, sin Resumen. */
const TEACHER_SPECIALIST_GROUPS: readonly NavGroup[] = [
  { id: 'main', label: null, items: [PANEL] },
  {
    id: 'docencia',
    label: 'Docencia',
    items: [
      {
        path: '/scheduling/schedule-slots',
        label: 'Mi Horario',
        icon: 'calendar_month',
        required: [Permission.ScheduleRead],
      },
    ],
  },
  {
    id: 'calificaciones',
    label: 'Calificaciones',
    items: [
      {
        path: '/grading/gradebook',
        label: 'Planilla de Notas',
        icon: 'table_rows',
        required: [Permission.GradeRead],
      },
    ],
  },
];

/** Perfiles globales que ven el menú completo (Dirección/Coordinación/Admin). */
export const GLOBAL_ROLES: readonly Role[] = [Role.Director, Role.Coordinator, Role.Administrative];

export function navGroupsFor(role: Role | null, isHomeroom: boolean): readonly NavGroup[] {
  if (role === Role.Teacher) {
    return isHomeroom ? TEACHER_HOMEROOM_GROUPS : TEACHER_SPECIALIST_GROUPS;
  }
  return GLOBAL_GROUPS;
}

/** Etiquetas legibles para el breadcrumb de la ruta activa. */
const ROUTE_LABELS: Readonly<Record<string, string>> = {
  dashboard: 'Panel',
  'academic-calendar': 'Calendario',
  directory: 'Directorio',
  enrollment: 'Matrícula',
  scheduling: 'Horario',
  grading: 'Calificaciones',
  gradebook: 'Planilla de Notas',
  'report-card': 'Boletines',
  evaluations: 'Evaluaciones',
  'term-results': 'Resultados por lapso',
  'annual-results': 'Resultados anuales',
  'school-profile': 'Perfil escolar',
  identity: 'Mi cuenta',
  account: 'Mi cuenta',
  users: 'Usuarios',
  students: 'Estudiantes',
  employees: 'Empleados',
  guardians: 'Representantes',
  people: 'Personas',
  subjects: 'Materias',
  courses: 'Cursos',
  'teacher-assignments': 'Asignaciones',
  enrollments: 'Matrículas',
  classrooms: 'Aulas',
  'schedule-slots': 'Bloques horarios',
  'school-years': 'Años escolares',
  'academic-levels': 'Niveles académicos',
  new: 'Nuevo',
};

const UUID_RE = /^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/i;

export function breadcrumbFor(url: string, role?: Role | null): readonly string[] {
  const path = url.split('?')[0] ?? '';

  // El docente no navega por catálogos: sus rutas tienen nombre propio.
  if (role === Role.Teacher) {
    if (/^\/enrollment\/enrollments(?:[/?]|$)/.test(path)) {
      return ['Mi Curso'];
    }
    if (/^\/scheduling\/schedule-slots(?:[/?]|$)/.test(path)) {
      return ['Mi Horario'];
    }
    if (/^\/grading\/gradebook(?:[/?]|$)/.test(path)) {
      return ['Planilla de Notas'];
    }
    if (/^\/grading\/report-card(?:[/?]|$)/.test(path)) {
      return ['Boletines'];
    }
    if (/^\/directory\/students\/[^/]+(?:[/?]|$)/.test(path)) {
      return ['Mi Curso', 'Ficha del estudiante'];
    }
  }

  // La administración de cuentas comparte prefijo con «Mi cuenta», pero su
  // breadcrumb es propio y no debe quedar como «Mi cuenta / Users».
  if (/^\/identity\/users(?:[/?]|$)/.test(path)) {
    return ['Sistema', 'Usuarios'];
  }

  const segments = path.split('/').filter(Boolean);
  return segments
    .filter((segment) => !UUID_RE.test(segment))
    .map((segment) => ROUTE_LABELS[segment] ?? segment.charAt(0).toUpperCase() + segment.slice(1));
}

/** Las tablas densas pueden usar el ancho completo del viewport. */
export function isFullBleedRoute(url: string): boolean {
  return /^\/(?:grading\/gradebook|enrollment\/enrollments|academic-calendar\/school-years|identity\/users)(?:[/?]|$)/.test(url);
}
