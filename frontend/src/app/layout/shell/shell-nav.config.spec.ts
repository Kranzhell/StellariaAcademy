import { describe, expect, it } from 'vitest';

import { Permission, Role } from '@core/auth/permissions';
import {
  breadcrumbFor,
  isFullBleedRoute,
  navGroupsFor,
} from './shell-nav.config';

describe('shell-nav.config', () => {
  function enrollmentItem(role: Role) {
    const group = navGroupsFor(role, false).find((item) => item.id === 'academia');
    return group?.items.find((item) => item.path === '/enrollment');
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
      'Calificaciones',
      'Planilla de Notas',
    ]);
  });

  it('la tabla de matrículas admin usa ancho fluido', () => {
    expect(isFullBleedRoute('/enrollment/enrollments')).toBe(true);
    expect(isFullBleedRoute('/enrollment/enrollments?course_id=abc')).toBe(true);
    expect(isFullBleedRoute('/grading/gradebook')).toBe(true);
    expect(isFullBleedRoute('/enrollment/courses')).toBe(false);
  });
});
