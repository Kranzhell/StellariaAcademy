// =============================================================================
// Grading DTOs — contrato Fase 6a (`backend-loco`)
// =============================================================================
// Evaluaciones, notas y resultados de lapso. Paginación plana `page/page_size`
// (`Page` de Loco) y decimales como string con 2 decimales (`"14.25"`).
// El bloque `Gradebook`/`MyScope` queda marcado como pendiente de 6b: el
// servicio conserva esos métodos contra sus endpoints hasta que se implementen.
// =============================================================================

import type { AcademicStage, GradingScale } from '@features/enrollment/enrollment.types';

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
  due_on?: string;
}

export interface UpdateEvaluationRequest {
  title?: string;
  description?: string | null;
  weight_percentage?: number;
  due_on?: string | null;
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
  via_homeroom_view: boolean;
}

/** Payload de `PUT /evaluations/{id}/grades/{enrollment_id}`. Exactamente uno. */
export interface GradeRequest {
  quantitative_grade?: number;
  qualitative_ebra?: QualitativeEbra;
  descriptive_progress?: DescriptiveProgress;
  observation?: string;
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

// ── Gradebook + my-scope (pendiente 6b) ───────────────────────────────────
// El backend de 6a no expone estos endpoints todavía; el servicio los conserva
// para no romper el home ni el placeholder del gradebook hasta 6b.

export interface CourseSubjectGradebookSummary {
  id: string;
  course_id: string;
  subject_id: string;
  course_section: string;
  subject_name: string;
  grading_scale: GradingScale | string;
  course_stage: AcademicStage | string;
}

export interface GradebookEnrollmentSummary {
  id: string;
  student_id: string;
  student_code: string | null;
  student_first_names: string | null;
  student_last_names: string | null;
  status: string;
}

export interface GradebookQuery {
  course_subject_id: string;
  term_id: string;
}

export interface GradebookResponse {
  course_subject: CourseSubjectGradebookSummary;
  term: TermEvalSummary;
  evaluations: EvaluationResponse[];
  enrollments: GradebookEnrollmentSummary[];
  grades: GradeResponse[];
  term_result: TermResultResponse | null;
}

export interface MyScopeResponse {
  stages: (AcademicStage | string)[];
  course_subjects: MyScopeCourseSubject[];
}

export interface MyScopeCourseSubject {
  id: string;
  course_id: string;
  course_section: string;
  subject_id: string;
  subject_name: string;
  grading_scale: GradingScale | string;
  course_stage: AcademicStage | string;
  available_terms: TermEvalSummary[];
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
  | 'forbidden'
  | 'validation_error';

export interface GradingError extends Error {
  code: GradingErrorCode | string;
}
