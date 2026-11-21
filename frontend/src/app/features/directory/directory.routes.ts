import { Routes } from '@angular/router';

import { Permission } from '@core/auth/permissions';
import { permissionGuard } from '@core/auth/permission.guard';
import { authGuard } from '@core/auth/auth.guard';

export default [
  {
    path: '',
    canActivate: [authGuard, permissionGuard([Permission.PersonRead])],
    children: [
      {
        path: '',
        pathMatch: 'full',
        loadComponent: () => import('./home/home.component').then((m) => m.HomeComponent),
      },
      {
        path: 'people/:id',
        loadComponent: () =>
          import('./people/detail/person-detail.component').then((m) => m.PersonDetailComponent),
      },
      {
        path: 'employees',
        canActivate: [permissionGuard([Permission.EmployeeRead])],
        loadComponent: () =>
          import('./employees/list/employees-list.component').then((m) => m.EmployeesListComponent),
      },
      {
        path: 'employees/new',
        canActivate: [permissionGuard([Permission.EmployeeManage])],
        loadComponent: () =>
          import('./employees/create/employees-create.component').then(
            (m) => m.EmployeesCreateComponent,
          ),
      },
      {
        path: 'employees/:id',
        canActivate: [permissionGuard([Permission.EmployeeRead])],
        loadComponent: () =>
          import('./employees/detail/employee-detail.component').then(
            (m) => m.EmployeeDetailComponent,
          ),
      },
      {
        path: 'students',
        loadComponent: () =>
          import('./students/list/students-list.component').then((m) => m.StudentsListComponent),
      },
      {
        path: 'students/new',
        canActivate: [permissionGuard([Permission.StudentManage])],
        loadComponent: () =>
          import('./students/create/students-create.component').then(
            (m) => m.StudentsCreateComponent,
          ),
      },
      {
        path: 'students/:id',
        loadComponent: () =>
          import('./students/detail/student-detail.component').then(
            (m) => m.StudentDetailComponent,
          ),
      },
      {
        path: 'guardians',
        loadComponent: () =>
          import('./guardians/list/guardians-list.component').then((m) => m.GuardiansListComponent),
      },
      {
        path: 'guardians/:id',
        loadComponent: () =>
          import('./guardians/detail/guardian-detail.component').then(
            (m) => m.GuardianDetailComponent,
          ),
      },
    ],
  },
] satisfies Routes;