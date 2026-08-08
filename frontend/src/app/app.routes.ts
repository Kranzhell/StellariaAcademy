import { Routes } from '@angular/router';

import { wildcardRedirectGuard } from './core/auth/wildcard-redirect.guard';

export const routes: Routes = [
  {
    path: '',
    loadComponent: () =>
      import('./layout/shell/shell.component').then((m) => m.ShellComponent),
    children: [
      {
        path: 'dashboard',
        loadChildren: () => import('./features/dashboard/dashboard.routes'),
      },
      {
        path: 'identity',
        loadChildren: () => import('./features/identity/identity.routes'),
      },
      {
        path: 'teacher',
        loadChildren: () => import('./features/teacher/teacher.routes'),
      },
      {
        path: 'academic-calendar',
        loadChildren: () => import('./features/academic-calendar/academic-calendar.routes'),
      },
      {
        path: 'directory',
        loadChildren: () => import('./features/directory/directory.routes'),
      },
      {
        path: 'enrollment',
        loadChildren: () => import('./features/enrollment/enrollment.routes'),
      },
      {
        path: 'scheduling',
        loadChildren: () => import('./features/scheduling/scheduling.routes'),
      },
      {
        path: 'grading',
        loadChildren: () => import('./features/grading/grading.routes'),
      },
    ],
  },
  {
    path: '**',
    canActivate: [wildcardRedirectGuard],
    children: [],
  },
];
