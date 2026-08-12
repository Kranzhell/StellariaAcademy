import { Routes } from '@angular/router';

import { authGuard } from '@core/auth/auth.guard';

export default [
  {
    path: '',
    canActivate: [authGuard],
    children: [
      {
        path: '',
        pathMatch: 'full',
        loadComponent: () => import('./home/home.component').then((m) => m.HomeComponent),
      },
      {
        path: 'evaluations',
        loadComponent: () =>
          import('./evaluations/list/evaluations-list.component').then(
            (m) => m.EvaluationsListComponent,
          ),
      },
      {
        path: 'grades',
        loadComponent: () =>
          import('./grades/list/grades-list.component').then((m) => m.GradesListComponent),
      },
      {
        path: 'term-results',
        loadComponent: () =>
          import('./term-results/list/term-results-list.component').then(
            (m) => m.TermResultsListComponent,
          ),
      },
    ],
  },
] satisfies Routes;
