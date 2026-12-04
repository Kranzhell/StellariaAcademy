import { CanMatchFn, Routes } from '@angular/router';

import { Permission, Role } from '@core/auth/permissions';
import { authGuard } from '@core/auth/auth.guard';
import { permissionGuard } from '@core/auth/permission.guard';
import { roleGuard } from '@core/auth/role.guard';

const ADMIN_ONLY = [Role.Director, Role.Coordinator, Role.Administrative] as const;
const ADMIN_MESSAGE =
  'Esa vista del directorio es administrativa. Te llevamos a tu Planilla de Notas.';
const AUTH = [authGuard, permissionGuard([Permission.PersonRead])];
const HAS_SEGMENTS: CanMatchFn = (_route, segments) => segments.length > 0;

export default [
  {
    path: '',
    canMatch: [HAS_SEGMENTS],
    canActivate: AUTH,
    children: [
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
        canActivate: [roleGuard([...ADMIN_ONLY, Role.Teacher], '/grading/gradebook', ADMIN_MESSAGE)],
        loadComponent: () =>
          import('./students/detail/student-detail.component').then(
            (m) => m.StudentDetailComponent,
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
        redirectTo: '/directory/students',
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
