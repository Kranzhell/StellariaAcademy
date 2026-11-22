import { CanMatchFn, Routes } from '@angular/router';

import { Permission, Role } from '@core/auth/permissions';
import { authGuard } from '@core/auth/auth.guard';
import { homeroomGuard } from '@core/auth/homeroom.guard';
import { permissionGuard } from '@core/auth/permission.guard';
import { roleGuard } from '@core/auth/role.guard';

const ADMIN_ONLY = [Role.Director, Role.Coordinator, Role.Administrative] as const;
const ADMIN_MESSAGE =
  'Esa vista de matrículas es administrativa. Te llevamos a tu Planilla de Notas.';
const AUTH = [authGuard, permissionGuard([Permission.SubjectRead])];
/** El padre hermano de «Mi Curso» solo vive en subrutas; la raíz la decide el redirect admin. */
const HAS_SEGMENTS: CanMatchFn = (_route, segments) => segments.length > 0;

export default [
  {
    // «Mi Curso» es el único submódulo admitido para docentes (y solo para el
    // Docente Guía). Va en un padre propio ANTES del bloque administrativo:
    // un canActivate de padre nunca puede ser relevado por un guard de hijo.
    path: '',
    canMatch: [HAS_SEGMENTS],
    canActivate: AUTH,
    children: [
      {
        path: 'enrollments',
        pathMatch: 'full',
        canActivate: [homeroomGuard()],
        loadComponent: () =>
          import('./enrollments/list/enrollments-list.component').then(
            (m) => m.EnrollmentsListComponent,
          ),
      },
    ],
  },
  {
    path: '',
    canActivate: [...AUTH, roleGuard(ADMIN_ONLY, '/grading/gradebook', ADMIN_MESSAGE)],
    children: [
      {
        path: '',
        pathMatch: 'full',
        redirectTo: '/enrollment/courses',
      },
      {
        path: 'subjects',
        loadComponent: () =>
          import('./subjects/list/subjects-list.component').then((m) => m.SubjectsListComponent),
      },
      {
        path: 'subjects/:id',
        loadComponent: () =>
          import('./subjects/detail/subject-detail.component').then(
            (m) => m.SubjectDetailComponent,
          ),
      },
      {
        path: 'courses',
        loadComponent: () =>
          import('./courses/list/courses-list.component').then((m) => m.CoursesListComponent),
      },
      {
        path: 'courses/:id',
        loadComponent: () =>
          import('./courses/detail/course-detail.component').then((m) => m.CourseDetailComponent),
      },
      {
        path: 'teacher-assignments',
        loadComponent: () =>
          import('./teacher-assignments/list/teacher-assignments-list.component').then(
            (m) => m.TeacherAssignmentsListComponent,
          ),
      },
      {
        path: 'teacher-assignments/:id',
        loadComponent: () =>
          import('./teacher-assignments/detail/teacher-assignment-detail.component').then(
            (m) => m.TeacherAssignmentDetailComponent,
          ),
      },
      {
        path: 'enrollments/:id',
        canActivate: [roleGuard(ADMIN_ONLY, '/grading/gradebook', ADMIN_MESSAGE)],
        loadComponent: () =>
          import('./enrollments/detail/enrollment-detail.component').then(
            (m) => m.EnrollmentDetailComponent,
          ),
      },
    ],
  },
] satisfies Routes;
