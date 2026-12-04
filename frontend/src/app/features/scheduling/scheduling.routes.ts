import { CanMatchFn, Routes } from '@angular/router';

import { Permission, Role } from '@core/auth/permissions';
import { authGuard } from '@core/auth/auth.guard';
import { permissionGuard } from '@core/auth/permission.guard';
import { roleGuard } from '@core/auth/role.guard';

const ADMIN_ONLY = [Role.Director, Role.Coordinator, Role.Administrative] as const;
const ADMIN_MESSAGE =
  'Esa vista de horarios es administrativa. Te llevamos a tu Planilla de Notas.';
const AUTH = [authGuard, permissionGuard([Permission.ScheduleRead])];
const HAS_SEGMENTS: CanMatchFn = (_route, segments) => segments.length > 0;

export default [
  {
    path: 'classrooms',
    pathMatch: 'full',
    redirectTo: '/scheduling/schedule-slots',
  },
  {
    path: 'classrooms/:id',
    redirectTo: '/scheduling/schedule-slots',
  },
  {
    path: '',
    canMatch: [HAS_SEGMENTS],
    canActivate: AUTH,
    children: [
      {
        path: 'schedule-slots',
        pathMatch: 'full',
        canActivate: [roleGuard([...ADMIN_ONLY, Role.Teacher], '/grading/gradebook', ADMIN_MESSAGE)],
        loadComponent: () =>
          import('./schedule-slots/list/schedule-slots-list.component').then(
            (m) => m.ScheduleSlotsListComponent,
          ),
      },
    ],
  },
  {
    path: '',
    canActivate: [...AUTH, roleGuard(ADMIN_ONLY, '/grading/gradebook', ADMIN_MESSAGE)],
    children: [
      {
        path: '',
        pathMatch: 'full',
        redirectTo: '/scheduling/schedule-slots',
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
