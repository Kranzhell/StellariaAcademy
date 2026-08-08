import { Routes } from '@angular/router';

import { authGuard } from '@core/auth/auth.guard';

export default [
  {
    path: 'account',
    loadComponent: () => import('./account/account.component').then((m) => m.AccountComponent),
    canActivate: [authGuard],
  },
  {
    path: 'login',
    loadComponent: () => import('./login/login.component').then((m) => m.LoginComponent),
  },
  {
    path: 'setup',
    loadComponent: () => import('./setup/setup.component').then((m) => m.SetupComponent),
  },
  { path: '**', redirectTo: 'login' },
] satisfies Routes;