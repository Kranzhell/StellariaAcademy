import { Routes } from '@angular/router';

import { Permission } from '@core/auth/permissions';
import { permissionGuard } from '@core/auth/permission.guard';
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
        // Matriz editable del libro de calificaciones por curso/materia/lapso.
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
      {
        path: 'annual-results',
        loadComponent: () =>
          import('./annual-results/list/annual-results-list.component').then(
            (m) => m.AnnualResultsListComponent,
          ),
      },
      {
        path: 'annual-results/:id',
        loadComponent: () =>
          import('./annual-results/detail/annual-result-detail.component').then(
            (m) => m.AnnualResultDetailComponent,
          ),
      },
      {
        path: 'report-card',
        loadComponent: () =>
          import('./report-card/report-card.component').then(
            (m) => m.ReportCardComponent,
          ),
      },
    ],
  },
] satisfies Routes;
