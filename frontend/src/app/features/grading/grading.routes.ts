import { Routes } from '@angular/router';

import { Permission } from '@core/auth/permissions';
import { permissionGuard } from '@core/auth/permission.guard';
import { homeroomGuard } from '@core/auth/homeroom.guard';
import { authGuard } from '@core/auth/auth.guard';

export default [
  {
    path: '',
    canActivate: [authGuard, permissionGuard([Permission.GradeRead])],
    children: [
      {
        path: '',
        pathMatch: 'full',
        loadComponent: () => import('./home/home.component').then((m) => m.HomeComponent),
      },
      {
        path: 'gradebook',
        data: { fullBleed: true },
        loadComponent: () =>
          import('./gradebook/gradebook.component').then((m) => m.GradebookComponent),
      },
      {
        path: 'evaluations',
        redirectTo: '',
        pathMatch: 'full',
      },
      {
        path: 'evaluations/:id',
        redirectTo: '',
      },
      {
        path: 'grades',
        redirectTo: 'gradebook',
        pathMatch: 'full',
      },
      { path: 'grades/:id', redirectTo: 'gradebook' },
      {
        path: 'term-results',
        redirectTo: '',
        pathMatch: 'full',
      },
      { path: 'term-results/:id', redirectTo: '' },
      {
        path: 'annual-results',
        redirectTo: '',
        pathMatch: 'full',
      },
      { path: 'annual-results/:id', redirectTo: '' },
      {
        path: 'report-card',
        canActivate: [homeroomGuard()],
        loadComponent: () =>
          import('./report-card/report-card.component').then(
            (m) => m.ReportCardComponent,
          ),
      },
    ],
  },
] satisfies Routes;
