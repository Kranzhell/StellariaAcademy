import { Routes } from '@angular/router';

import { Permission, Role } from '@core/auth/permissions';
import { authGuard } from '@core/auth/auth.guard';
import { permissionGuard } from '@core/auth/permission.guard';
import { roleGuard } from '@core/auth/role.guard';

// Rutas autenticadas del feature identity (`account` y administración de
// cuentas). `login` y `setup` se montan a nivel de app en `app.routes.ts`
// para evitar que el shell autenticado las envuelva — Iteración 20b.
export default [
  {
    path: 'account',
    loadComponent: () => import('./account/account.component').then((m) => m.AccountComponent),
    canActivate: [authGuard],
  },
  {
    path: 'users',
    canActivate: [
      permissionGuard([Permission.UserRead]),
      roleGuard(
        [Role.Director, Role.Coordinator],
        '/dashboard',
        'Solo Dirección y Coordinación gestionan cuentas.',
      ),
    ],
    loadComponent: () =>
      import('./users/users.component').then((m) => m.UsersComponent),
  },
  { path: '**', redirectTo: 'account' },
] satisfies Routes;
