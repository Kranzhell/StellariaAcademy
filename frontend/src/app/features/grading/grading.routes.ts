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
        // Iter 22: gradebook placeholder. Iter 23 sustituye el componente
        // por la matriz editable.
        path: 'gradebook',
        loadComponent: () =>
          import('./gradebook/gradebook.component').then((m) => m.GradebookComponent),
      },
      {
        path: 'evaluations',
        loadComponent: () =>
          import('./evaluations/list/evaluations-list.component').then(
            (m) => m.EvaluationsListComponent,
          ),
      },
      {
        path: 'evaluations/:id',
        loadComponent: () =>
          import('./evaluations/detail/evaluation-detail.component').then(
            (m) => m.EvaluationDetailComponent,
          ),
      },
      {
        path: 'grades',
        loadComponent: () =>
          import('./grades/list/grades-list.component').then((m) => m.GradesListComponent),
      },
      {
        path: 'grades/:id',
        loadComponent: () =>
          import('./grades/detail/grade-detail.component').then(
            (m) => m.GradeDetailComponent,
          ),
      },
      {
        path: 'term-results',
        loadComponent: () =>
          import('./term-results/list/term-results-list.component').then(
            (m) => m.TermResultsListComponent,
          ),
      },
      {
        path: 'term-results/:id',
        loadComponent: () =>
          import('./term-results/detail/term-result-detail.component').then(
            (m) => m.TermResultDetailComponent,
          ),
      },
    ],
  },
] satisfies Routes;
