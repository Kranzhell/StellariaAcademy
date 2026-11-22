import { Routes } from '@angular/router';

import { Permission, Role } from '@core/auth/permissions';
import { permissionGuard } from '@core/auth/permission.guard';
import { roleGuard } from '@core/auth/role.guard';
import { authGuard } from '@core/auth/auth.guard';

const ADMIN_ONLY = [Role.Director, Role.Coordinator, Role.Administrative] as const;

export default [
  {
    path: '',
    canActivate: [
      authGuard,
      permissionGuard([Permission.AcademicCalendarRead]),
      roleGuard(
        ADMIN_ONLY,
        '/grading/gradebook',
        'Esa vista del calendario académico es administrativa. Te llevamos a tu Planilla de Notas.',
      ),
    ],
    children: [
      {
        path: '',
        pathMatch: 'full',
        loadComponent: () => import('./home/home.component').then((m) => m.HomeComponent),
      },
      {
        path: 'school-years',
        loadComponent: () =>
          import('./school-years/list/school-years-list.component').then(
            (m) => m.SchoolYearsListComponent,
          ),
      },
      {
        path: 'school-years/:id',
        loadComponent: () =>
          import('./school-years/detail/school-year-detail.component').then(
            (m) => m.SchoolYearDetailComponent,
          ),
      },
      {
        path: 'academic-levels',
        loadComponent: () =>
          import('./academic-levels/list/academic-levels-list.component').then(
            (m) => m.AcademicLevelsListComponent,
          ),
      },
      {
        path: 'academic-levels/:id',
        loadComponent: () =>
          import('./academic-levels/detail/academic-level-detail.component').then(
            (m) => m.AcademicLevelDetailComponent,
          ),
      },
    ],
  },
] satisfies Routes;
