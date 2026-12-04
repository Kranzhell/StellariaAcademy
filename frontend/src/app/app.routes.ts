import { Routes } from '@angular/router';

import { authGuard } from './core/auth/auth.guard';
import {
  passwordChangeRequiredGuard,
  passwordChangeScreenGuard,
} from './core/auth/password-change.guard';
import { wildcardRedirectGuard } from './core/auth/wildcard-redirect.guard';

export const routes: Routes = [
  {
    path: 'identity/login',
    loadComponent: () =>
      import('./features/identity/login/login.component').then((m) => m.LoginComponent),
  },
  {
    path: 'identity/setup',
    loadComponent: () =>
      import('./features/identity/setup/setup.component').then((m) => m.SetupComponent),
  },
  {
    path: 'identity/forgot',
    loadComponent: () =>
      import('./features/identity/forgot/forgot.component').then((m) => m.ForgotComponent),
  },
  {
    path: 'identity/reset',
    loadComponent: () =>
      import('./features/identity/reset/reset.component').then((m) => m.ResetComponent),
  },
  {
    path: 'identity/change-password',
    canActivate: [passwordChangeScreenGuard],
    loadComponent: () =>
      import('./features/identity/change-password/change-password.component').then(
        (m) => m.ChangePasswordComponent,
      ),
  },
  {
    path: '',
    canActivate: [authGuard, passwordChangeRequiredGuard],
    loadComponent: () =>
      import('./layout/shell/shell.component').then((m) => m.ShellComponent),
    children: [
      { path: '', pathMatch: 'full', redirectTo: 'dashboard' },
      {
        path: 'dashboard',
        loadChildren: () => import('./features/dashboard/dashboard.routes'),
      },
      {
        path: 'identity',
        loadChildren: () => import('./features/identity/identity.routes'),
      },
      {
        path: 'academic-calendar',
        loadChildren: () => import('./features/academic-calendar/academic-calendar.routes'),
      },
      {
        path: 'directory',
        loadChildren: () => import('./features/directory/directory.routes'),
      },
      {
        path: 'enrollment',
        loadChildren: () => import('./features/enrollment/enrollment.routes'),
      },
      {
        path: 'scheduling',
        loadChildren: () => import('./features/scheduling/scheduling.routes'),
      },
      {
        path: 'grading',
        loadChildren: () => import('./features/grading/grading.routes'),
      },
      {
        path: 'settings',
        loadChildren: () => import('./features/settings/settings.routes'),
      },
    ],
  },
  {
    path: '**',
    canActivate: [wildcardRedirectGuard],
    children: [],
  },
];