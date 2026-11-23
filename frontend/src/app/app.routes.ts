import { Routes } from '@angular/router';

import { authGuard } from './core/auth/auth.guard';
import {
  passwordChangeRequiredGuard,
  passwordChangeScreenGuard,
} from './core/auth/password-change.guard';
import { wildcardRedirectGuard } from './core/auth/wildcard-redirect.guard';

export const routes: Routes = [
  // Rutas públicas de identidad: viven FUERA del shell autenticado
  // para que login y setup tengan el viewport completo disponible
  // (el shell come ~112px entre header sticky + padding del main,
  // y eso estaba clipeando el form del setup y el marker inferior
  // del brand panel en login). Iteración 20b.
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
  // Cambio obligatorio: autenticada pero FUERA del shell (sin sidebar ni
  // navegación a otros módulos) hasta que se establezca la clave definitiva.
  {
    path: 'identity/change-password',
    canActivate: [passwordChangeScreenGuard],
    loadComponent: () =>
      import('./features/identity/change-password/change-password.component').then(
        (m) => m.ChangePasswordComponent,
      ),
  },
  // Rutas autenticadas envueltas por el shell (header sticky con
  // wordmark + nav + avatar pill + menú de usuario).
  {
    path: '',
    canActivate: [authGuard, passwordChangeRequiredGuard],
    loadComponent: () =>
      import('./layout/shell/shell.component').then((m) => m.ShellComponent),
    children: [
      // La raíz no tiene componente propio: redirige al panel. Sin esto el
      // shell se activa con el outlet vacío y el usuario queda "pegado" en
      // "/" (la ruta "**" nunca se evalúa porque el shell sí matchea).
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