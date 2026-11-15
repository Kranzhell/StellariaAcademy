import { Routes } from '@angular/router';

import { Permission } from '@core/auth/permissions';
import { permissionGuard } from '@core/auth/permission.guard';
import { authGuard } from '@core/auth/auth.guard';

export default [
  {
    path: '',
    canActivate: [authGuard, permissionGuard([Permission.ScheduleRead])],
    children: [
      {
        path: '',
        pathMatch: 'full',
        loadComponent: () => import('./home/home.component').then((m) => m.HomeComponent),
      },
      {
        path: 'classrooms',
        loadComponent: () =>
          import('./classrooms/list/classrooms-list.component').then(
            (m) => m.ClassroomsListComponent,
          ),
      },
      {
        path: 'classrooms/:id',
        loadComponent: () =>
          import('./classrooms/detail/classroom-detail.component').then(
            (m) => m.ClassroomDetailComponent,
          ),
      },
      {
        path: 'schedule-slots',
        loadComponent: () =>
          import('./schedule-slots/list/schedule-slots-list.component').then(
            (m) => m.ScheduleSlotsListComponent,
          ),
      },
      {
        path: 'schedule-slots/:id',
        loadComponent: () =>
          import('./schedule-slots/detail/schedule-slot-detail.component').then(
            (m) => m.ScheduleSlotDetailComponent,
          ),
      },
    ],
  },
] satisfies Routes;