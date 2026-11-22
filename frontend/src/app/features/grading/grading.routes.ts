import { Routes } from '@angular/router';

import { Permission, Role } from '@core/auth/permissions';
import { permissionGuard } from '@core/auth/permission.guard';
import { roleGuard } from '@core/auth/role.guard';
import { homeroomGuard } from '@core/auth/homeroom.guard';
import { authGuard } from '@core/auth/auth.guard';

// Listados avanzados: solo Dirección, Coordinación y Administración. El
// docente redirected por URL a su Planilla de Notas con un toast informativo.
const ADMIN_ONLY = [Role.Director, Role.Coordinator, Role.Administrative] as const;

export default [
  {
    path: '',
    canActivate: [authGuard, permissionGuard([Permission.GradeRead])],
    children: [
      {
        // Home sin guard de rol: `home.component.ts` ya detecta al docente con
        // `showScopeBanner()` y le muestra atajos válidos (Planilla + Boletines)
        // y auto-navega al gradebook con su primer curso/materia. Bloquearlo
        // con roleGuard rompería ese aterrizaje; se mantiene accesible.
        path: '',
        pathMatch: 'full',
        loadComponent: () => import('./home/home.component').then((m) => m.HomeComponent),
      },
      {
        // Matriz editable del libro de calificaciones por curso/materia/lapso.
        // Tabla densa: el Shell usa el ancho fluido para esta ruta.
        path: 'gradebook',
        data: { fullBleed: true },
        loadComponent: () =>
          import('./gradebook/gradebook.component').then((m) => m.GradebookComponent),
      },
      {
        path: 'evaluations',
        canActivate: [roleGuard(ADMIN_ONLY)],
        loadComponent: () =>
          import('./evaluations/list/evaluations-list.component').then(
            (m) => m.EvaluationsListComponent,
          ),
      },
      {
        path: 'evaluations/:id',
        canActivate: [roleGuard(ADMIN_ONLY)],
        loadComponent: () =>
          import('./evaluations/detail/evaluation-detail.component').then(
            (m) => m.EvaluationDetailComponent,
          ),
      },
      {
        // El antiguo detalle/listado de Notas quedó absorbido por la Planilla.
        path: 'grades',
        redirectTo: 'gradebook',
        pathMatch: 'full',
      },
      { path: 'grades/:id', redirectTo: 'gradebook' },
      {
        path: 'term-results',
        canActivate: [roleGuard(ADMIN_ONLY)],
        loadComponent: () =>
          import('./term-results/list/term-results-list.component').then(
            (m) => m.TermResultsListComponent,
          ),
      },
      {
        path: 'term-results/:id',
        canActivate: [roleGuard(ADMIN_ONLY)],
        loadComponent: () =>
          import('./term-results/detail/term-result-detail.component').then(
            (m) => m.TermResultDetailComponent,
          ),
      },
      {
        path: 'annual-results',
        canActivate: [roleGuard(ADMIN_ONLY)],
        loadComponent: () =>
          import('./annual-results/list/annual-results-list.component').then(
            (m) => m.AnnualResultsListComponent,
          ),
      },
      {
        path: 'annual-results/:id',
        canActivate: [roleGuard(ADMIN_ONLY)],
        loadComponent: () =>
          import('./annual-results/detail/annual-result-detail.component').then(
            (m) => m.AnnualResultDetailComponent,
          ),
      },
      {
        // Boletín integral: los roles globales pasan; entre docentes solo el
        // Docente Guía (el backend ya devuelve 403 al resto del equipo de aula).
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
