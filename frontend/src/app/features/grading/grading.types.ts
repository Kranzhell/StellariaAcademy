// =============================================================================
// Grading DTOs — contrato Fase 6b (`backend`)
// =============================================================================
// Evaluaciones, notas, resultados de lapso y anuales, reparación, boletín,
// gradebook y alcance. Paginación plana `page/page_size` (`Page` de Loco) y
// decimales como string con 2 decimales (`"14.25"`). `final_grade` es el
// entero `CEIL` de la definitiva anual de Bachillerato.
// =============================================================================

import type {
  AcademicStage,
  EnrollmentCourseSummary,
  EnrollmentStudentSummary,
  GradingRegime,
} from '@features/enrollment/enrollment.types';

export interface Page<T> {
  items: T[];
  page: number;
  page_size: number;
  total_pages: number;
  total_items: number;
}

/** Página que además indica si el acceso es de solo lectura por ser guía. */
export interface GradingPage<T> extends Page<T> {
  via_homeroom_view: boolean;
}

export type EvaluationStatus = 'draft' | 'published' | 'closed' | 'cancelled';

/** Escala EBRA de evaluaciones y lapsos de Primaria. */
export type QualitativeEbra = 'E' | 'B' | 'R' | 'A';

/** Progreso descriptivo de Preescolar. */
export type DescriptiveProgress = 'initiated' | 'in_progress' | 'consolidated';

/** Estados del resultado anual por materia. */
export type AnnualResultStatus =
  | 'in_progress'
  | 'promoted'
  | 'passed'
  | 'in_remediation'
  | 'passed_remediation'
  | 'failed';

/** Literal final anual de Primaria. */
export type FinalLetter = 'A' | 'B' | 'C' | 'D' | 'E';

// ── Evaluations ────────────────────────────────────────────────────────────

export interface CourseSubjectEvalSummary {
  id: string;
  course_id: string;
  subject_id: string;
}

export interface TermEvalSummary {
  id: string;
  term_number: number;
  name: string | null;
  /** Opcionales para no romper clientes/fixtures anteriores; ausente = abierto. */
  is_open?: boolean;
  force_open?: boolean;
}

export interface EvaluationResponse {
  id: string;
  course_subject_id: string;
  term_id: string;
  teacher_assignment_id: string | null;
  evaluation_number: number;
  title: string;
  description: string | null;
  status: EvaluationStatus;
  weight_percentage: string | null;
  due_on: string | null;
  published_at: string | null;
  closed_at: string | null;
  created_at: string;
  updated_at: string;
  course_subject: CourseSubjectEvalSummary | null;
  term: TermEvalSummary | null;
}

export interface CreateEvaluationRequest {
  term_id: string;
  teacher_assignment_id?: string;
  title: string;
  description?: string;
  weight_percentage?: number;
  /// Crea la evaluación ya publicada, lista para calificar en un solo paso.
  auto_publish?: boolean;
}

export interface UpdateEvaluationRequest {
  title?: string;
  description?: string | null;
  weight_percentage?: number;
  teacher_assignment_id?: string | null;
  status?: EvaluationStatus;
}

export interface ListEvaluationsParams {
  term_id?: string;
  status?: EvaluationStatus;
  page?: number;
  page_size?: number;
}

// ── Grades ──────────────────────────────────────────────────────────────────

export interface EvaluationSummaryForGrade {
  id: string;
  title: string;
  evaluation_number: number;
  term_id: string;
  status: EvaluationStatus;
}

export interface GradeResponse {
  id: string;
  enrollment_id: string;
  course_subject_id: string;
  evaluation_id: string;
  graded_by_employee_id: string | null;
  quantitative_grade: string | null;
  qualitative_ebra: QualitativeEbra | null;
  descriptive_progress: DescriptiveProgress | null;
  observation: string | null;
  graded_at: string;
  voided_at: string | null;
  voided_by_employee_id: string | null;
  void_reason: string | null;
  supersedes_grade_id: string | null;
  evaluation: EvaluationSummaryForGrade | null;
  /** Lapso de la evaluación, legible. */
  term?: TermEvalSummary | null;
  /** Estudiante de la matrícula, legible. */
  student?: EnrollmentStudentSummary | null;
  /** Nombre de la materia del curso. */
  subject_name?: string | null;
  /** Régimen de calificación derivado de la etapa del nivel. */
  grading_regime?: GradingRegime | string | null;
  /** Curso de la materia, con nivel y año legibles. */
  course?: EnrollmentCourseSummary | null;
  via_homeroom_view: boolean;
}

/** Payload de `PUT /evaluations/{id}/grades/{enrollment_id}`. Exactamente uno. */
export interface GradeRequest {
  quantitative_grade?: number;
  qualitative_ebra?: QualitativeEbra;
  descriptive_progress?: DescriptiveProgress;
  observation?: string;
  /** Motivo de la corrección; queda en la auditoría y en la nota sustituida. */
  reason?: string;
}

export interface VoidGradeBody {
  void_reason: string;
}

export interface ListGradesParams {
  evaluation_id?: string;
  enrollment_id?: string;
  term_id?: string;
  include_voided?: boolean;
  page?: number;
  page_size?: number;
}

// ── Term subject results ────────────────────────────────────────────────────

export interface TermResultResponse {
  id: string;
  enrollment_id: string;
  course_subject_id: string;
  term_id: string;
  quantitative_final: string | null;
  qualitative_ebra: QualitativeEbra | null;
  descriptive_summary: string | null;
  calculated_at: string;
  closed_at: string | null;
  closed_by_employee_id: string | null;
  term: TermEvalSummary | null;
  /** Estudiante de la matrícula, legible. */
  student?: EnrollmentStudentSummary | null;
  /** Nombre de la materia del curso. */
  subject_name?: string | null;
  /** Régimen de calificación derivado de la etapa del nivel. */
  grading_regime?: GradingRegime | string | null;
  /** Curso de la materia, con nivel y año legibles. */
  course?: EnrollmentCourseSummary | null;
  via_homeroom_view: boolean;
}

export interface TermResultEntryInput {
  enrollment_id: string;
  descriptive_summary: string;
}

export interface CalculateTermResultsRequest {
  results?: TermResultEntryInput[];
}

export interface ListTermResultsParams {
  term_id?: string;
  page?: number;
  page_size?: number;
}

/** Respuesta del cálculo de lapso: filas escritas y estudiantes omitidos. */
export interface TermCalculationResponse {
  calculated: number;
  skipped: number;
}

// ── Annual subject results + remediation ────────────────────────────────────

export interface AnnualResultSummary {
  id: string;
  enrollment_id: string;
  course_subject_id: string;
  status: AnnualResultStatus;
  regular_grade: string | null;
  final_grade: number | null;
  final_letter: FinalLetter | null;
  remediation_grade: string | null;
  remediation_date: string | null;
  remediation_notes: string | null;
  calculated_at: string;
  closed_at: string | null;
  closed_by_employee_id: string | null;
  /** Estudiante de la matrícula, legible. */
  student?: EnrollmentStudentSummary | null;
  /** Nombre de la materia del curso. */
  subject_name?: string | null;
  /** Régimen de calificación derivado de la etapa del nivel. */
  grading_regime?: GradingRegime | string | null;
  /** Curso de la materia, con nivel y año legibles. */
  course?: EnrollmentCourseSummary | null;
}

export interface AnnualResultResponse extends AnnualResultSummary {
  via_homeroom_view: boolean;
}

export interface ListAnnualResultsParams {
  enrollment_id?: string;
  page?: number;
  page_size?: number;
}

export interface AnnualCalculationResponse {
  calculated: number;
  skipped: number;
}

export interface RemediationRequest {
  remediation_grade: number;
  remediation_date?: string;
  remediation_notes?: string;
}

// ── Report card ─────────────────────────────────────────────────────────────

export interface ReportCardStudent {
  id: string;
  student_code: string | null;
  first_names: string;
  last_names: string;
}

export interface ReportCardCourse {
  id: string;
  section: string;
  school_year_id: string;
  academic_level_id: string;
  academic_level_name: string;
  stage: AcademicStage | string;
  grading_regime: string;
}

export interface ReportCardTermResult {
  term_id: string;
  term_number: number;
  quantitative_final: string | null;
  qualitative_ebra: QualitativeEbra | null;
  descriptive_summary: string | null;
}

export interface ReportCardSubject {
  course_subject_id: string;
  subject_id: string;
  subject_name: string;
  report_card_order: number | null;
  term_results: ReportCardTermResult[];
  annual_result: AnnualResultSummary | null;
}

export interface ReportCardResponse {
  enrollment_id: string;
  student: ReportCardStudent;
  course: ReportCardCourse;
  terms: TermEvalSummary[];
  subjects: ReportCardSubject[];
  integral_letter: FinalLetter | null;
  general_average: string | null;
  via_homeroom_view: boolean;
}

// ── Gradebook + my-scope ────────────────────────────────────────────────────

export interface GradebookCourseSubject {
  id: string;
  course_id: string;
  subject_id: string;
  course_section: string;
  subject_name: string;
  course_stage: AcademicStage | string;
  grading_regime: string;
}

export interface GradebookEnrollment {
  id: string;
  student_id: string;
  student_code: string | null;
  first_names: string | null;
  last_names: string | null;
  status: string;
}

export interface GradebookResponse {
  course_subject: GradebookCourseSubject;
  term: TermEvalSummary;
  evaluations: EvaluationResponse[];
  /** Borradores del lapso: se muestran en auditoría, nunca son calificables. */
  draft_evaluations: EvaluationResponse[];
  enrollments: GradebookEnrollment[];
  grades: GradeResponse[];
  term_results: TermResultResponse[];
  via_homeroom_view: boolean;
  can_write: boolean;
}

export interface GradebookQuery {
  course_subject_id: string;
  term_id: string;
}

export interface MyScopeResponse {
  stages: (AcademicStage | string)[];
  course_subjects: MyScopeCourseSubject[];
  /** `true` solo para docentes guía del año activo (Bloque 2, navegación). */
  is_homeroom?: boolean;
}

export interface MyScopeCourseSubject {
  id: string;
  course_id: string;
  course_section: string;
  /** Nombre del nivel (`4.to Grado`) para rotular el curso en la planilla. */
  level_name?: string | null;
  subject_id: string;
  subject_name: string;
  course_stage: AcademicStage | string;
  grading_regime: string;
  can_write: boolean;
  available_terms: TermEvalSummary[];
}

// ── Auditoría de notas (roles de oficina) ───────────────────────────────────

export interface AuditTermSummary {
  id: string;
  term_number: number;
  name: string | null;
  is_open: boolean;
  force_open: boolean;
}

export interface AuditKpis {
  courses_total: number;
  courses_ready: number;
  courses_with_pending: number;
  draft_evaluations: number;
}

export interface AuditSubjectRow {
  course_subject_id: string;
  subject_name: string;
  teacher_name: string | null;
  is_specialty: boolean;
  draft_evaluations: number;
  published_evaluations: number;
  loaded_grades: number;
  expected_grades: number;
  missing_grades: number;
  results_consolidated_count: number;
  status: 'ready' | 'pending' | 'empty' | string;
}

export interface AuditCourseRow {
  course_id: string;
  level_name: string;
  section: string;
  stage: string;
  grading_regime: string;
  homeroom_teacher_name: string | null;
  active_enrollments_count: number;
  subjects_total: number;
  subjects_ready: number;
  subjects_with_pending: number;
  draft_evaluations: number;
  missing_grades: number;
  status: 'ready' | 'pending' | 'empty' | string;
  subjects: AuditSubjectRow[];
}

export interface AuditSummaryResponse {
  school_year_id: string;
  school_year_name: string;
  term: AuditTermSummary;
  generated_at: string;
  kpis: AuditKpis;
  courses: AuditCourseRow[];
}

// ── Errores de dominio ──────────────────────────────────────────────────────

export type GradingErrorCode =
  | 'academic_term_closed'
  | 'school_year_closed'
  | 'evaluation_weight_exceeded'
  | 'evaluation_weights_incomplete'
  | 'evaluation_status_invalid'
  | 'evaluation_not_published'
  | 'grade_regime_mismatch'
  | 'grade_already_voided'
  | 'enrollment_not_active'
  | 'annual_result_terms_incomplete'
  | 'remediation_regime_invalid'
  | 'annual_result_not_in_remediation'
  | 'report_card_incomplete'
  | 'forbidden'
  | 'validation_error';

export interface GradingError extends Error {
  code: GradingErrorCode | string;
}
