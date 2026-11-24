// =============================================================================
// RBAC espejo del backend
// =============================================================================
// Espejo de `backend/src/core/authz.rs`. La autoridad sigue siendo el
// backend: este modulo solo permite filtrar la navegacion y pre-redirigir
// en el frontend. Cualquier endpoint protegido que el frontend invoque
// seguira siendo validado por el servidor; el frontend nunca infiere
// autorizacion a partir de un texto enviado por el cliente.
//
// Para anadir un permiso:
//   1. Declarar el variant en `Permission` y registrarlo en el mapa
//      `ROLE_PERMISSIONS` de su rol correspondiente.
//   2. Anadir el mismo variant en `Permission` de Rust y mapearlo en
//      `Role::has_permission` de `backend/src/core/authz.rs`.
//   3. Aplicar `RequirePermission<...>` en el handler del backend.
//
// Mantener este archivo sincronizado con el backend es responsabilidad
// del cambio que anade o quita permisos.
// =============================================================================

export const Role = {
  Director: 'director',
  Coordinator: 'coordinator',
  Administrative: 'administrative',
  Teacher: 'teacher',
} as const;
export type Role = (typeof Role)[keyof typeof Role];

export const Permission = {
  AcademicCalendarManage: 'academic_calendar.manage',
  AcademicCalendarRead: 'academic_calendar.read',
  PersonManage: 'person.manage',
  PersonRead: 'person.read',
  EmployeeManage: 'employee.manage',
  EmployeeRead: 'employee.read',
  StudentManage: 'student.manage',
  StudentRead: 'student.read',
  GuardianManage: 'guardian.manage',
  GuardianRead: 'guardian.read',
  SubjectManage: 'subject.manage',
  SubjectRead: 'subject.read',
  CourseManage: 'course.manage',
  CourseRead: 'course.read',
  CourseSubjectManage: 'course_subject.manage',
  CourseSubjectRead: 'course_subject.read',
  TeacherAssignmentManage: 'teacher_assignment.manage',
  TeacherAssignmentRead: 'teacher_assignment.read',
  EnrollmentManage: 'enrollment.manage',
  EnrollmentRead: 'enrollment.read',
  ClassroomManage: 'classroom.manage',
  ClassroomRead: 'classroom.read',
  ScheduleManage: 'schedule.manage',
  ScheduleRead: 'schedule.read',
  EvaluationManage: 'evaluation.manage',
  EvaluationRead: 'evaluation.read',
  GradeManage: 'grade.manage',
  GradeRead: 'grade.read',
  TermResultManage: 'term_result.manage',
  AnnualResultManage: 'annual_result.manage',
  UserManage: 'user.manage',
  UserRead: 'user.read',
  SchoolProfileManage: 'school_profile.manage',
} as const;
export type Permission = (typeof Permission)[keyof typeof Permission];

const ALL_PERMISSIONS: readonly Permission[] = Object.values(Permission);

// Dirección delega la escritura de evaluaciones/notas en el docente asignado y
// conserva la consolidación oficial. Coordinación es «Director 2»: además sin
// la identidad del plantel, exclusiva de Dirección (Etapa 12).
const SUPERUSER_PERMISSIONS: ReadonlySet<Permission> = new Set(
  ALL_PERMISSIONS.filter(
    (permission) =>
      permission !== Permission.EvaluationManage && permission !== Permission.GradeManage,
  ),
);
const COORDINATOR_PERMISSIONS: ReadonlySet<Permission> = new Set(
  [...SUPERUSER_PERMISSIONS].filter(
    (permission) => permission !== Permission.SchoolProfileManage,
  ),
);

// Administrative: read-all, manage sobre Students/Guardians/Enrollments.
const ADMINISTRATIVE_PERMISSIONS: ReadonlySet<Permission> = new Set<Permission>([
  Permission.AcademicCalendarRead,
  Permission.PersonRead,
  Permission.EmployeeRead,
  Permission.StudentManage,
  Permission.StudentRead,
  Permission.GuardianManage,
  Permission.GuardianRead,
  Permission.SubjectRead,
  Permission.CourseRead,
  Permission.CourseSubjectRead,
  Permission.TeacherAssignmentRead,
  Permission.EnrollmentManage,
  Permission.EnrollmentRead,
  Permission.ClassroomRead,
  Permission.ScheduleRead,
  Permission.EvaluationRead,
  Permission.GradeRead,
]);

// Teacher: lectura general + gestión de evaluaciones y calificaciones.
// Nota: no incluye EmployeeRead ni UserRead.
const TEACHER_PERMISSIONS: ReadonlySet<Permission> = new Set<Permission>([
  Permission.AcademicCalendarRead,
  Permission.PersonRead,
  Permission.StudentRead,
  Permission.GuardianRead,
  Permission.SubjectRead,
  Permission.CourseRead,
  Permission.CourseSubjectRead,
  Permission.TeacherAssignmentRead,
  Permission.EnrollmentRead,
  Permission.ClassroomRead,
  Permission.ScheduleRead,
  Permission.EvaluationRead,
  Permission.EvaluationManage,
  Permission.GradeRead,
  Permission.GradeManage,
]);

const ROLE_PERMISSIONS: Record<Role, ReadonlySet<Permission>> = {
  [Role.Director]: SUPERUSER_PERMISSIONS,
  [Role.Coordinator]: COORDINATOR_PERMISSIONS,
  [Role.Administrative]: ADMINISTRATIVE_PERMISSIONS,
  [Role.Teacher]: TEACHER_PERMISSIONS,
};

export function roleHasPermission(role: Role, permission: Permission): boolean {
  return ROLE_PERMISSIONS[role].has(permission);
}

// ── Etiquetas humanas de rol (UI en español) ────────────────────────────

export const ROLE_LABELS: Readonly<Record<Role, string>> = {
  [Role.Director]: 'Director/a',
  [Role.Coordinator]: 'Coordinador/a',
  [Role.Administrative]: 'Administrativo/a',
  [Role.Teacher]: 'Docente',
};

/** Etiqueta legible del rol; cadena vacía si no hay sesión. */
export function roleLabel(role: Role | null | undefined): string {
  return role ? (ROLE_LABELS[role] ?? role) : '';
}
