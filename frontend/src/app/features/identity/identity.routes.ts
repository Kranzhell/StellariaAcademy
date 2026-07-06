import { Routes } from '@angular/router';

import { authGuard } from '@core/auth/auth.guard';

export default [
  {
    path: '',
    loadComponent: () => import('./home/home.component').then((m) => m.HomeComponent),
    canActivate: [authGuard],
  },
  {
    path: 'login',
    loadComponent: () => import('./login/login.component').then((m) => m.LoginComponent),
  },
  {
    path: 'bootstrap',
    loadComponent: () =>
      import('./bootstrap/bootstrap.component').then((m) => m.BootstrapComponent),
  },
  { path: '**', redirectTo: 'login' },
] satisfies Routes;
