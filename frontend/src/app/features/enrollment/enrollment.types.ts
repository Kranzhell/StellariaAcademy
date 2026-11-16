// =============================================================================
// Enrollment DTOs
// =============================================================================
// Espejo de `backend/src/views/enrollments.rs`. Contrato HTTP nuevo:
//   * Paginación Loco: `page` / `page_size` con metadata aplanada.
//   * Sin escala manual: el `grading_regime` es derivado de la etapa del nivel
//     del curso y viaja como campo de solo lectura en las respuestas.
//   * `course_subjects` se direccionan por su propio id
//     (`/courses/{course_id}/subjects/{course_subject_id}`).
// =============================================================================

export interface Page<T> {
  items: T[];
  page: number;
  page_size: number;
  total_pages: number;
  total_items: number;
}

// ── Etapas y régimen derivado ─────────────────────────────────────────────

export type AcademicStage = 'preschool' | 'primary' | 'high_school';
export type GradingRegime = 'descriptive' | 'qualitative_primary' | 'quantitative_1_20';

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

export const GRADING_REGIME_LABEL: Readonly<Record<GradingRegime, string>> = {
  descriptive: 'Descriptiva (Preescolar)',
  qualitative_primary: 'Cualitativa E/B/R/A (Primaria)',
  quantitative_1_20: 'Cuantitativa 1–20 (Bachillerato)',
};

// ── Subjects ──────────────────────────────────────────────────────────────

export interface SubjectResponse {
  id: string;
  code: string | null;
  name: string;
  is_specialty: boolean;
  report_card_order: number | null;
  applies_to_preschool: boolean;
  applies_to_primary: boolean;
}

export interface CreateSubjectInput {
  code?: string;
  name: string;
  is_specialty?: boolean;
  report_card_order?: number;
  /// Etapas en las que se dicta la materia (la UI ya no escribe códigos).
  applies_to_preschool?: boolean;
  applies_to_primary?: boolean;
}

export interface UpdateSubjectInput {
  code?: string | null;
  name?: string;
  is_specialty?: boolean;
  report_card_order?: number;
  applies_to_preschool?: boolean;
  applies_to_primary?: boolean;
}

export interface ListSubjectsParams {
  page?: number;
  page_size?: number;
  is_specialty?: boolean;
  stage?: AcademicStage | string;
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
  stage: AcademicStage | string;
  grading_regime: GradingRegime | string;
}

export interface CourseResponse {
  id: string;
  school_year_id: string;
  academic_level_id: string;
  section: string;
  homeroom_teacher_id: string | null;
  max_capacity: number;
  /// Derivado de la etapa; nunca se elige en el formulario.
  grading_regime: GradingRegime | string;
  school_year: SchoolYearSummary | null;
  academic_level: AcademicLevelSummary;
  /// Docente de Aula / Profesor Guía con nombre legible (nunca el UUID solo).
  homeroom_teacher: EmployeeSummary | null;
  /// Docente auxiliar / asistente del aula (sin acceso a notas).
  assistant_teacher_id?: string | null;
  assistant_teacher?: EmployeeSummary | null;
  /// Docente suplente / secundario del aula (sin acceso a notas).
  substitute_teacher_id?: string | null;
  substitute_teacher?: EmployeeSummary | null;
  /// Curso del que se heredó el pensum al abrir esta sección, si hubo.
  copied_from_course_id?: string | null;
  /// Cantidad de materias copiadas desde `copied_from_course_id`.
  copied_course_subjects?: number;
  /// Cantidad de materias del catálogo enlazadas automáticamente al crear el curso.
  populated_course_subjects?: number;
}

export interface CreateCourseInput {
  school_year_id: string;
  academic_level_id: string;
  homeroom_teacher_id?: string | null;
  assistant_teacher_id?: string | null;
  substitute_teacher_id?: string | null;
  max_capacity?: number;
}

export interface UpdateCourseInput {
  homeroom_teacher_id?: string | null;
  assistant_teacher_id?: string | null;
  substitute_teacher_id?: string | null;
  max_capacity?: number;
}

export interface ListCoursesParams {
  page?: number;
  page_size?: number;
  school_year_id?: string;
  academic_level_id?: string;
  homeroom_teacher_id?: string;
}

// ── Course subjects (sub-recurso de /courses/{id}/subjects) ──────────────

export interface SubjectSummary {
  id: string;
  code: string | null;
  name: string;
  is_specialty: boolean;
}

export interface CourseSubjectResponse {
  id: string;
  course_id: string;
  subject_id: string;
  weekly_hours: number;
  report_card_order: number | null;
  /// Derivado del curso → nivel → etapa.
  grading_regime: GradingRegime | string;
  subject: SubjectSummary;
}

export interface CreateCourseSubjectInput {
  subject_id: string;
  weekly_hours?: number;
  report_card_order?: number;
  /// Docente explícito; si se omite, el backend auto-asigna al Docente de Aula
  /// en Preescolar/Primaria para materias regulares.
  teacher_employee_id?: string;
  teacher_role?: TeacherAssignmentRole;
  /// Replica el alta en las demás secciones del mismo año y nivel.
  propagate_to_siblings?: boolean;
}

export interface UpdateCourseSubjectInput {
  weekly_hours?: number;
  report_card_order?: number;
  /// Replica horas y orden en las demás secciones del mismo año y nivel.
  propagate_to_siblings?: boolean;
}

export interface DeleteCourseSubjectParams {
  /// Quita la materia también de las secciones hermanas.
  propagate_to_siblings?: boolean;
}

export interface ListCourseSubjectsParams {
  page?: number;
  page_size?: number;
}

// ── Teacher assignments ──────────────────────────────────────────────────

export type TeacherAssignmentRole = 'primary' | 'co_teacher' | 'assistant' | 'substitute';
export type TeacherAssignmentStatus = 'active' | 'inactive';
export type EmployeeType = 'teacher' | 'administrative' | 'director' | 'coordinator';

export interface CourseSubjectSummary {
  id: string;
  course_id: string;
  subject_id: string;
  subject_name: string | null;
  /// Curso de la materia con sección, nivel y año legibles.
  course: EnrollmentCourseSummary | null;
}

export interface EmployeeSummary {
  id: string;
  employee_code: string | null;
  employee_type: EmployeeType | string;
  first_names: string | null;
  last_names: string | null;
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
  page?: number;
  page_size?: number;
  course_subject_id?: string;
  employee_id?: string;
}

// ── Specialist assignments (especialista del año) ────────────────────────

export interface SpecialistAssignmentResponse {
  subject: SubjectSummary;
  employee: EmployeeSummary;
  /// Cantidad de cursos/secciones del año que atiende.
  course_subjects: number;
}

export interface CreateSpecialistAssignmentInput {
  school_year_id: string;
  subject_id: string;
  employee_id: string;
}

export interface ListSpecialistAssignmentsParams {
  page?: number;
  page_size?: number;
  school_year_id?: string;
}

export interface DeleteSpecialistAssignmentParams {
  school_year_id: string;
  subject_id: string;
  employee_id: string;
}

export interface AvailableTeachersParams {
  school_year_id: string;
  /// Cargo que se va a cubrir; define qué slot del curso en edición se exime.
  for?: 'homeroom' | 'assistant' | 'substitute' | 'specialist';
  /// Curso en edición: su Docente Guía actual sigue siendo elegible.
  exclude_course_id?: string;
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
  first_names: string | null;
  last_names: string | null;
}

export interface EnrollmentCourseSummary {
  id: string;
  section: string;
  school_year_id: string;
  academic_level_id: string;
  /// Nivel académico legible (p. ej. `4.to Grado`).
  academic_level_name: string | null;
  /// Año escolar legible (p. ej. `Año Escolar 2026-2027`).
  school_year_name: string | null;
}

export interface EnrollmentResponse {
  id: string;
  student_id: string;
  school_year_id: string;
  course_id: string;
  status: EnrollmentStatus | string;
  enrollment_date: string;
  withdrawal_date: string | null;
  student: EnrollmentStudentSummary | null;
  course: EnrollmentCourseSummary | null;
}

/// `school_year_id` es opcional: el backend lo deriva del curso y, si se
/// envía, exige que coincida.
export interface CreateEnrollmentInput {
  student_id: string;
  course_id: string;
  school_year_id?: string;
  enrollment_date?: string;
}

export interface UpdateEnrollmentStatusInput {
  status: EnrollmentStatus;
  withdrawal_date?: string;
}

export interface ListEnrollmentsParams {
  page?: number;
  page_size?: number;
  student_id?: string;
  school_year_id?: string;
  course_id?: string;
  status?: EnrollmentStatus;
}

// ── Legacy (Fases 4–6) ────────────────────────────────────────────────────
// El feature `grading` todavía consume estos tipos del contrato anterior. Se
// retirarán cuando Grading se adapte a su fase; Enrollment ya no los usa.
export type GradingScale =
  | 'quantitative_1_20'
  | 'qualitative_letters_a_e'
  | 'qualitative_descriptive_ebra';

export const GRADING_SCALE_LABEL: Readonly<Record<GradingScale, string>> = {
  quantitative_1_20: 'Cuantitativa 1–20',
  qualitative_letters_a_e: 'Cualitativa A–E',
  qualitative_descriptive_ebra: 'Cualitativa E/B/R/A',
};
