// =============================================================================
// Enrollment DTOs
// =============================================================================
// Espejo de `backend/src/modules/enrollments/dto.rs`. Mantener sincronizado
// cuando el backend añada o cambie campos.
//
// Iteración 15: write MVP. Cubre POST + PATCH + DELETE para las 5 entidades
// (subjects, courses, course_subjects, teacher_assignments, enrollments).
// Los PATCH de enrollments siguen siendo update_enrollment_status (la entidad
// no permite edición libre — máquina de estados en backend).
// =============================================================================

export interface Page<T> {
  items: T[];
  next_cursor: string | null;
}

// ── Subjects ──────────────────────────────────────────────────────────────

export type GradingScale =
  | 'quantitative_1_20'
  | 'qualitative_letters_a_e'
  | 'qualitative_descriptive_ebra';

export const GRADING_SCALE_LABEL: Readonly<Record<GradingScale, string>> = {
  quantitative_1_20: 'Cuantitativa 1–20',
  qualitative_letters_a_e: 'Cualitativa A–E',
  qualitative_descriptive_ebra: 'Cualitativa E/B/R/A',
};

export type AcademicStage = 'preschool' | 'primary' | 'high_school';

export const STAGE_LABEL: Readonly<Record<AcademicStage, string>> = {
  preschool: 'Preescolar',
  primary: 'Primaria',
  high_school: 'Bachillerato',
};

export const STAGE_TONE: Readonly<Record<AcademicStage, string>> = {
  preschool: 'bg-(--color-accent-warm-soft) text-(--color-accent-warm)',
  primary: 'bg-(--color-accent-warm-soft) text-(--color-accent-warm)',
  high_school: 'bg-(--color-accent) text-(--color-accent-contrast)',
};

export const STAGE_DEFAULT_GRADING_SCALE: Readonly<Record<AcademicStage, GradingScale>> = {
  preschool: 'qualitative_letters_a_e',
  primary: 'qualitative_letters_a_e',
  high_school: 'quantitative_1_20',
};

export interface SubjectResponse {
  id: string;
  code: string | null;
  name: string;
  is_specialty: boolean;
  report_card_order: number | null;
  default_grading_scale: GradingScale | string;
  created_at: string;
  updated_at: string;
}

export interface CreateSubjectInput {
  code?: string;
  name: string;
  is_specialty?: boolean;
  report_card_order?: number;
  default_grading_scale?: GradingScale;
}

export interface UpdateSubjectInput {
  code?: string | null;
  name?: string;
  is_specialty?: boolean;
  report_card_order?: number;
  default_grading_scale?: GradingScale;
}

export interface ListSubjectsParams {
  cursor?: string;
  limit?: number;
  is_specialty?: boolean;
}

// ── Courses ───────────────────────────────────────────────────────────────

export interface SchoolYearSummary {
  id: string;
  code: string;
  name: string;
}

export interface AcademicLevelSummary {
  id: string;
  level_number: number;
  name: string;
  /// Aditivo en Iter 22 (ADR-0011): etapa pedagógica del nivel.
  /// `"preschool"`, `"primary"` o `"high_school"`.
  stage?: AcademicStage | string;
  /// Aditivo en Iter 22 (ADR-0011): escala por defecto del nivel.
  /// Hint de UI; la autoridad del `course_subject.grading_scale` es
  /// la del par curso-materia concreto.
  default_grading_scale?: GradingScale | string;
}

export interface CourseResponse {
  id: string;
  school_year_id: string;
  academic_level_id: string;
  section: string;
  homeroom_teacher_id: string | null;
  max_capacity: number;
  created_at: string;
  updated_at: string;
  school_year: SchoolYearSummary | null;
  academic_level: AcademicLevelSummary | null;
}

export interface CreateCourseInput {
  school_year_id: string;
  academic_level_id: string;
  section: string;
  homeroom_teacher_id?: string | null;
  max_capacity?: number;
}

export interface UpdateCourseInput {
  section?: string;
  homeroom_teacher_id?: string | null;
  max_capacity?: number;
}

export interface ListCoursesParams {
  cursor?: string;
  limit?: number;
  school_year_id?: string;
  academic_level_id?: string;
  /// Filtra cursos cuyo `homeroom_teacher_id` coincide con el UUID dado.
  /// Usado por la UI para que el docente vea solo los cursos donde es guía.
  homeroom_teacher_id?: string;
}

// ── Course subjects (sub-recurso de /courses/{id}/subjects) ──────────────

export interface SubjectSummary {
  id: string;
  code: string | null;
  name: string;
}

export interface CourseSubjectResponse {
  id: string;
  course_id: string;
  subject_id: string;
  grading_scale: GradingScale | string;
  weekly_hours: number;
  report_card_order: number | null;
  created_at: string;
  updated_at: string;
  subject: SubjectSummary | null;
}

export interface CreateCourseSubjectInput {
  subject_id: string;
  grading_scale?: GradingScale;
  weekly_hours?: number;
  report_card_order?: number;
}

export interface UpdateCourseSubjectInput {
  grading_scale?: GradingScale;
  weekly_hours?: number;
  report_card_order?: number;
}

export interface ListCourseSubjectsParams {
  cursor?: string;
  limit?: number;
}

// ── Teacher assignments ──────────────────────────────────────────────────

export type TeacherAssignmentRole = 'primary' | 'co_teacher' | 'assistant' | 'substitute';
export type TeacherAssignmentStatus = 'active' | 'inactive';
export type EmployeeType = 'teacher' | 'administrative' | 'director' | 'coordinator';

export interface CourseSubjectSummary {
  id: string;
  course_id: string;
  subject_id: string;
  /// Aditivo en Iter 22 (ADR-0011). El backend es autoridad del
  /// invariante `scale_mismatch` per ADR-0011 §D4.
  grading_scale?: GradingScale | string;
}

export interface EmployeeSummary {
  id: string;
  employee_code: string | null;
  employee_type: EmployeeType | string;
}

export interface TeacherAssignmentResponse {
  id: string;
  course_subject_id: string;
  employee_id: string;
  role: TeacherAssignmentRole | string;
  status: TeacherAssignmentStatus | string;
  valid_from: string | null;
  valid_until: string | null;
  workload_percentage: string;
  created_at: string;
  updated_at: string;
  course_subject: CourseSubjectSummary | null;
  employee: EmployeeSummary | null;
}

export interface CreateTeacherAssignmentInput {
  course_subject_id: string;
  employee_id: string;
  role?: TeacherAssignmentRole;
  status?: TeacherAssignmentStatus;
  valid_from?: string;
  valid_until?: string;
  workload_percentage?: number;
}

export interface UpdateTeacherAssignmentInput {
  role?: TeacherAssignmentRole;
  status?: TeacherAssignmentStatus;
  valid_from?: string;
  valid_until?: string;
  workload_percentage?: number;
}

export interface ListTeacherAssignmentsParams {
  cursor?: string;
  limit?: number;
  course_subject_id?: string;
  employee_id?: string;
}

// ── Enrollments ───────────────────────────────────────────────────────────

export type EnrollmentStatus =
  | 'active'
  | 'withdrawn'
  | 'transferred'
  | 'promoted'
  | 'repeating'
  | 'graduated'
  | 'cancelled';

export const ENROLLMENT_STATUS_LABEL: Readonly<Record<EnrollmentStatus, string>> = {
  active: 'Activa',
  withdrawn: 'Retirada',
  transferred: 'Trasladada',
  promoted: 'Promovida',
  repeating: 'Repite',
  graduated: 'Graduada',
  cancelled: 'Cancelada',
};

export const ENROLLMENT_STATUS_TONE: Readonly<Record<EnrollmentStatus, string>> = {
  active: 'bg-(--color-accent-warm-soft) text-(--color-accent-warm)',
  withdrawn: 'bg-(--color-surface-sunken) text-(--color-text-muted)',
  transferred: 'bg-(--color-surface-sunken) text-(--color-text-muted)',
  promoted: 'bg-(--color-accent-warm-soft) text-(--color-accent-warm)',
  repeating: 'bg-(--color-surface-sunken) text-(--color-text-muted)',
  graduated: 'bg-(--color-accent-warm-soft) text-(--color-accent-warm)',
  cancelled: 'bg-(--color-danger-soft) text-(--color-danger)',
};

export interface EnrollmentStudentSummary {
  id: string;
  student_code: string | null;
}

export interface EnrollmentCourseSummary {
  id: string;
  section: string;
  school_year_id: string;
  academic_level_id: string;
}

export interface EnrollmentResponse {
  id: string;
  student_id: string;
  school_year_id: string;
  course_id: string;
  status: EnrollmentStatus | string;
  enrollment_date: string;
  withdrawal_date: string | null;
  created_at: string;
  updated_at: string;
  student: EnrollmentStudentSummary | null;
  course: EnrollmentCourseSummary | null;
}

export interface CreateEnrollmentInput {
  student_id: string;
  school_year_id: string;
  course_id: string;
  enrollment_date?: string;
}

export interface UpdateEnrollmentStatusInput {
  status: EnrollmentStatus;
  withdrawal_date?: string;
}

export interface ListEnrollmentsParams {
  cursor?: string;
  limit?: number;
  student_id?: string;
  school_year_id?: string;
  course_id?: string;
  status?: EnrollmentStatus;
}