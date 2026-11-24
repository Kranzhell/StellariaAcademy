import { Permission, Role, roleHasPermission } from './permissions';

describe('roleHasPermission', () => {
  describe('Director', () => {
    it('should delegate evaluation and grade writing but keep consolidation', () => {
      for (const permission of Object.values(Permission)) {
        const delegated =
          permission === Permission.EvaluationManage || permission === Permission.GradeManage;
        expect(roleHasPermission(Role.Director, permission)).toBe(!delegated);
      }
    });
  });

  describe('Coordinator', () => {
    it('should mirror Director minus school profile management', () => {
      const excluded: Permission[] = [
        Permission.SchoolProfileManage,
        Permission.EvaluationManage,
        Permission.GradeManage,
      ];
      for (const permission of Object.values(Permission)) {
        expect(roleHasPermission(Role.Coordinator, permission)).toBe(!excluded.includes(permission));
      }
    });
  });

  describe('Administrative', () => {
    it('should have read permissions on all domains', () => {
      const readPermissions: Permission[] = [
        Permission.AcademicCalendarRead,
        Permission.PersonRead,
        Permission.EmployeeRead,
        Permission.StudentRead,
        Permission.GuardianRead,
        Permission.SubjectRead,
        Permission.CourseRead,
        Permission.CourseSubjectRead,
        Permission.TeacherAssignmentRead,
        Permission.EnrollmentRead,
        Permission.ClassroomRead,
        Permission.ScheduleRead,
        Permission.EvaluationRead,
        Permission.GradeRead,
      ];
      for (const permission of readPermissions) {
        expect(roleHasPermission(Role.Administrative, permission)).toBe(true);
      }
    });

    it('should manage only students, guardians and enrollments', () => {
      const managePermissions: Permission[] = [
        Permission.StudentManage,
        Permission.GuardianManage,
        Permission.EnrollmentManage,
      ];
      for (const permission of managePermissions) {
        expect(roleHasPermission(Role.Administrative, permission)).toBe(true);
      }
    });

    it('should not manage users, calendar, employees, academics, schedules, evaluations, grades', () => {
      const deniedManage: Permission[] = [
        Permission.UserManage,
        Permission.UserRead,
        Permission.AcademicCalendarManage,
        Permission.EmployeeManage,
        Permission.SubjectManage,
        Permission.CourseManage,
        Permission.CourseSubjectManage,
        Permission.TeacherAssignmentManage,
        Permission.ClassroomManage,
        Permission.ScheduleManage,
        Permission.EvaluationManage,
        Permission.GradeManage,
        Permission.TermResultManage,
        Permission.AnnualResultManage,
      ];
      for (const permission of deniedManage) {
        expect(roleHasPermission(Role.Administrative, permission)).toBe(false);
      }
    });
  });

  describe('Teacher', () => {
    it('should read across the board', () => {
      const readPermissions: Permission[] = [
        Permission.AcademicCalendarRead,
        Permission.PersonRead,
        Permission.StudentRead,
        Permission.GuardianRead,
        Permission.SubjectRead,
        Permission.CourseRead,
        Permission.CourseSubjectRead,
        Permission.TeacherAssignmentRead,
        Permission.EnrollmentRead,
        Permission.ClassroomRead,
        Permission.ScheduleRead,
        Permission.EvaluationRead,
        Permission.GradeRead,
      ];
      for (const permission of readPermissions) {
        expect(roleHasPermission(Role.Teacher, permission)).toBe(true);
      }
    });

    it('should manage only evaluations and grades', () => {
      expect(roleHasPermission(Role.Teacher, Permission.EvaluationManage)).toBe(true);
      expect(roleHasPermission(Role.Teacher, Permission.GradeManage)).toBe(true);
    });

    it('should not have any other manage permission', () => {
      const otherManage: Permission[] = Object.values(Permission).filter(
        (p) => p.endsWith('.manage') && !['evaluation.manage', 'grade.manage'].includes(p),
      );
      for (const permission of otherManage) {
        expect(roleHasPermission(Role.Teacher, permission)).toBe(false);
      }
    });

    it('should not see employees or users (no EmployeeRead, no UserRead)', () => {
      expect(roleHasPermission(Role.Teacher, Permission.EmployeeRead)).toBe(false);
      expect(roleHasPermission(Role.Teacher, Permission.UserRead)).toBe(false);
    });
  });
});
