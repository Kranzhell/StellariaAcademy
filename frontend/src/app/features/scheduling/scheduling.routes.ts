import { CanMatchFn, Routes } from '@angular/router';

import { Permission, Role } from '@core/auth/permissions';
import { authGuard } from '@core/auth/auth.guard';
import { permissionGuard } from '@core/auth/permission.guard';
import { roleGuard } from '@core/auth/role.guard';

const ADMIN_ONLY = [Role.Director, Role.Coordinator, Role.Administrative] as const;
const ADMIN_MESSAGE =
  'Esa vista de horarios es administrativa. Te llevamos a tu Planilla de Notas.';
const AUTH = [authGuard, permissionGuard([Permission.ScheduleRead])];
/** El padre hermano de «Mi Horario» solo vive en subrutas; la raíz la decide el redirect admin. */
const HAS_SEGMENTS: CanMatchFn = (_route, segments) => segments.length > 0;

export default [
  {
    // «Mi Horario» es la vista de lectura del docente. Va en un padre propio
    // ANTES del bloque administrativo: un canActivate de padre no puede ser
    // relevado por un guard de hijo.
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
        path: 'schedule-slots/:id',
        loadComponent: () =>
          import('./schedule-slots/detail/schedule-slot-detail.component').then(
            (m) => m.ScheduleSlotDetailComponent,
          ),
      },
    ],
  },
] satisfies Routes;
