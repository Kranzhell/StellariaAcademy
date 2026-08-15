import { Routes } from '@angular/router';

import { authGuard } from '@core/auth/auth.guard';

// Rutas autenticadas del feature identity (solo `account`).
// `login` y `setup` se montan a nivel de app en `app.routes.ts`
// para evitar que el shell autenticado las envuelva — Iteración 20b.
export default [
  {
    path: 'account',
    loadComponent: () => import('./account/account.component').then((m) => m.AccountComponent),
    canActivate: [authGuard],
  },
  { path: '**', redirectTo: 'account' },
] satisfies Routes;