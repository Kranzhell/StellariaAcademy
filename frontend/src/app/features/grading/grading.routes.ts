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
        // Nadie en oficina gestiona indicadores: el docente lo hace dentro de
        // la Planilla. Las URLs viejas vuelven a la auditoría.
        path: 'evaluations',
        redirectTo: '',
        pathMatch: 'full',
      },
      {
        path: 'evaluations/:id',
        redirectTo: '',
      },
      {
        // El antiguo detalle/listado de Notas quedó absorbido por la Planilla.
        path: 'grades',
        redirectTo: 'gradebook',
        pathMatch: 'full',
      },
      { path: 'grades/:id', redirectTo: 'gradebook' },
      {
        // Listados técnicos retirados en ADR-0021: la consolidación anual vive
        // en el detalle del año escolar y en el boletín.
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
