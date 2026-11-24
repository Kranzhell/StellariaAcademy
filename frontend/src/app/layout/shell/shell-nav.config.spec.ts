import { describe, expect, it } from 'vitest';

import { Permission, Role, roleHasPermission } from '@core/auth/permissions';
import {
  breadcrumbFor,
  isFullBleedRoute,
  navGroupsFor,
} from './shell-nav.config';

describe('shell-nav.config', () => {
  function navItem(role: Role, groupId: string, path: string) {
    const group = navGroupsFor(role, false).find((item) => item.id === groupId);
    return group?.items.find((item) => item.path === path);
  }

  function enrollmentItem(role: Role) {
    return navItem(role, 'academia', '/enrollment');
  }

  it('Matrícula es un acordeón con cuatro sub-ítems y permisos reales', () => {
    const item = enrollmentItem(Role.Director);
    expect(item?.expandable).toBe(true);
    expect(item?.children?.map((child) => child.path)).toEqual([
      '/enrollment/courses',
      '/enrollment/subjects',
      '/enrollment/teacher-assignments',
      '/enrollment/enrollments',
    ]);
    expect(item?.children?.map((child) => child.label)).toEqual([
      'Cursos',
      'Materias',
      'Asignaciones',
      'Matrículas',
    ]);
    expect(item?.children?.map((child) => child.required?.[0])).toEqual([
      Permission.CourseRead,
      Permission.SubjectRead,
      Permission.TeacherAssignmentRead,
      Permission.EnrollmentRead,
    ]);
  });

  it('todos los roles globales conservan el acordeón (Administración incluida)', () => {
    for (const role of [Role.Director, Role.Coordinator, Role.Administrative]) {
      expect(enrollmentItem(role)?.children).toHaveLength(4);
    }
  });

  it('Directorio, Calendario y Horario son acordeones con permisos reales', () => {
    const directory = navItem(Role.Director, 'personas', '/directory');
    expect(directory?.expandable).toBe(true);
    expect(directory?.children?.map((child) => child.path)).toEqual([
      '/directory/students',
      '/directory/employees',
      '/directory/guardians',
    ]);
    expect(directory?.children?.map((child) => child.required?.[0])).toEqual([
      Permission.StudentRead,
      Permission.EmployeeRead,
      Permission.GuardianRead,
    ]);

    const calendar = navItem(Role.Director, 'academia', '/academic-calendar');
    expect(calendar?.expandable).toBe(true);
    expect(calendar?.children?.map((child) => child.path)).toEqual([
      '/academic-calendar/school-years',
      '/academic-calendar/academic-levels',
    ]);
    expect(calendar?.children?.every((child) => child.required?.[0] === Permission.AcademicCalendarRead)).toBe(true);

    const schedule = navItem(Role.Director, 'academia', '/scheduling');
    expect(schedule?.expandable).toBe(true);
    expect(schedule?.children?.map((child) => child.path)).toEqual([
      '/scheduling/schedule-slots',
      '/scheduling/classrooms',
    ]);
    expect(schedule?.children?.map((child) => child.required?.[0])).toEqual([
      Permission.ScheduleRead,
      Permission.ClassroomRead,
    ]);
  });

  it('los tres acordeones conservan sus hijos en todos los roles globales', () => {
    for (const role of [Role.Director, Role.Coordinator, Role.Administrative]) {
      expect(navItem(role, 'personas', '/directory')?.children).toHaveLength(3);
      expect(navItem(role, 'academia', '/academic-calendar')?.children).toHaveLength(2);
      expect(navItem(role, 'academia', '/scheduling')?.children).toHaveLength(2);
    }
  });

  it('Sistema tiene Usuarios según UserRead y Perfil escolar solo para Dirección', () => {
    const visibleSistema = (role: Role) =>
      (navGroupsFor(role, false).find((item) => item.id === 'sistema')?.items ?? [])
        .filter((item) => !item.required || item.required.some((p) => roleHasPermission(role, p)))
        .map((item) => item.label);
    expect(visibleSistema(Role.Director)).toEqual(['Usuarios', 'Perfil escolar']);
    expect(visibleSistema(Role.Coordinator)).toEqual(['Usuarios']);
    expect(visibleSistema(Role.Administrative)).toEqual([]);
    const users = navItem(Role.Director, 'sistema', '/identity/users');
    expect(users?.icon).toBe('manage_accounts');
    expect(users?.required).toEqual([Permission.UserRead]);
  });

  it('el breadcrumb del docente usa etiquetas de su alcance', () => {
    expect(breadcrumbFor('/enrollment/enrollments', Role.Teacher)).toEqual(['Mi Curso']);
    expect(breadcrumbFor('/scheduling/schedule-slots?q=abc', Role.Teacher)).toEqual([
      'Mi Horario',
    ]);
    expect(breadcrumbFor('/grading/gradebook', Role.Teacher)).toEqual(['Planilla de Notas']);
    expect(breadcrumbFor('/grading/report-card', Role.Teacher)).toEqual(['Boletines']);
    expect(
      breadcrumbFor('/directory/students/00000000-0000-0000-0000-0000000000d1', Role.Teacher),
    ).toEqual(['Mi Curso', 'Ficha del estudiante']);
  });

  it('sin rol el breadcrumb mantiene el comportamiento anterior', () => {
    expect(breadcrumbFor('/enrollment/enrollments')).toEqual(['Matrícula', 'Matrículas']);
    expect(breadcrumbFor('/grading/gradebook', Role.Director)).toEqual([
      'Auditoría de notas',
      'Planilla',
    ]);
    expect(breadcrumbFor('/grading/report-card', Role.Coordinator)).toEqual([
      'Auditoría de notas',
      'Boletines',
    ]);
    expect(breadcrumbFor('/grading', Role.Administrative)).toEqual(['Auditoría de notas']);
  });

  it('el breadcrumb de Usuarios dice Sistema / Usuarios', () => {
    expect(breadcrumbFor('/identity/users', Role.Director)).toEqual(['Sistema', 'Usuarios']);
    expect(breadcrumbFor('/identity/users?page=2', Role.Coordinator)).toEqual([
      'Sistema',
      'Usuarios',
    ]);
    expect(breadcrumbFor('/identity/account', Role.Director)[0]).toBe('Mi cuenta');
  });

  it('las tablas densas admin usan ancho fluido', () => {
    expect(isFullBleedRoute('/enrollment/enrollments')).toBe(true);
    expect(isFullBleedRoute('/enrollment/enrollments?course_id=abc')).toBe(true);
    expect(isFullBleedRoute('/grading/gradebook')).toBe(true);
    expect(isFullBleedRoute('/academic-calendar/school-years')).toBe(true);
    expect(isFullBleedRoute('/academic-calendar/school-years?page=2')).toBe(true);
    expect(isFullBleedRoute('/identity/users')).toBe(true);
    expect(isFullBleedRoute('/identity/users?page=2')).toBe(true);
    expect(isFullBleedRoute('/enrollment/courses')).toBe(false);
    expect(isFullBleedRoute('/academic-calendar/academic-levels')).toBe(false);
  });
});
