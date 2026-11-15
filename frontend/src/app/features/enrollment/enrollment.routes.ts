import { Routes } from '@angular/router';

import { Permission } from '@core/auth/permissions';
import { permissionGuard } from '@core/auth/permission.guard';
import { authGuard } from '@core/auth/auth.guard';

export default [
  {
    path: '',
    canActivate: [authGuard, permissionGuard([Permission.SubjectRead])],
    children: [
      {
        path: '',
        pathMatch: 'full',
        loadComponent: () => import('./home/home.component').then((m) => m.HomeComponent),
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
        path: 'enrollments',
        loadComponent: () =>
          import('./enrollments/list/enrollments-list.component').then(
            (m) => m.EnrollmentsListComponent,
          ),
      },
      {
        path: 'enrollments/:id',
        loadComponent: () =>
          import('./enrollments/detail/enrollment-detail.component').then(
            (m) => m.EnrollmentDetailComponent,
          ),
      },
    ],
  },
] satisfies Routes;