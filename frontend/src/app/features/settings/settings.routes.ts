import { Routes } from '@angular/router';

import { Permission, Role } from '@core/auth/permissions';
import { permissionGuard } from '@core/auth/permission.guard';
import { roleGuard } from '@core/auth/role.guard';

export default [
  {
    path: 'school-profile',
    canActivate: [
      permissionGuard([Permission.SchoolProfileManage]),
      roleGuard(
        [Role.Director],
        '/dashboard',
        'Solo la Dirección puede editar la identidad del plantel.',
      ),
    ],
    loadComponent: () =>
      import('./school-profile/school-profile.component').then(
        (m) => m.SchoolProfileComponent,
      ),
  },
] satisfies Routes;
