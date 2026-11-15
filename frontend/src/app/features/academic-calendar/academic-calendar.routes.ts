import { Routes } from '@angular/router';

import { Permission } from '@core/auth/permissions';
import { permissionGuard } from '@core/auth/permission.guard';
import { authGuard } from '@core/auth/auth.guard';

export default [
  {
    path: '',
    canActivate: [authGuard, permissionGuard([Permission.AcademicCalendarRead])],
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
