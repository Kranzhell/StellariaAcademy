// =============================================================================
// Grading DTOs
// =============================================================================
// Espejo de `backend/src/modules/grading/dto.rs`. Mantener sincronizado
// cuando el backend añada o cambie campos.
//
// Novedades Iteración 11:
// - `GradeResponse.via_homeroom_view` y `TermResultResponse.via_homeroom_view`
//   marcan con `true` las notas/resultados visibles para el solicitante
//   únicamente porque es docente-guía del curso del estudiante (no porque
//   imparta la materia). Ver ADR-0010 §D5-bis.3.
//
// Novedades Iteración 22 (ADR-0011):
// - Nuevos tipos `GradebookResponse` + `MyScopeResponse` para la matriz
//   del gradebook y el picker del home.
// - `CourseSubjectEvalSummary` no cambia; los nuevos campos viven en
//   `CourseSubjectGradebookSummary` (vista agregada del gradebook).
// =============================================================================

import type { AcademicStage, GradingScale } from '@features/enrollment/enrollment.types';

export interface Page<T> {
  items: T[];
  next_cursor: string | null;
}

export type EvaluationStatus = 'draft' | 'published' | 'closed' | 'cancelled';
export type QualitativeGrade = 'E' | 'B' | 'R' | 'A' | 'C' | 'D';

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
  course_subject_id: string;
  term_id: string;
  teacher_assignment_id?: string;
  evaluation_number: number;
  title: string;
  description?: string;
  weight_percentage?: number;
  due_on?: string;
  status?: EvaluationStatus;
}

export interface ListEvaluationsParams {
  cursor?: string;
  limit?: number;
  course_subject_id?: string;
  term_id?: string;
  status?: EvaluationStatus;
}

// ── Grades ──────────────────────────────────────────────────────────────────

export interface EvaluationSummaryForGrade {
  id: string;
  title: string;
  evaluation_number: number;
}

export interface GradeResponse {
  id: string;
  enrollment_id: string;
  course_subject_id: string;
  evaluation_id: string;
  graded_by_employee_id: string | null;
  quantitative_grade: string | null;
  qualitative_grade: QualitativeGrade | null;
  observation: string | null;
  graded_at: string;
  voided_at: string | null;
  voided_by_employee_id: string | null;
  void_reason: string | null;
  supersedes_grade_id: string | null;
  evaluation: EvaluationSummaryForGrade | null;
  via_homeroom_view: boolean;
}

export interface CreateGradeRequest {
  enrollment_id: string;
  course_subject_id: string;
  evaluation_id: string;
  graded_by_employee_id?: string;
  quantitative_grade?: number;
  qualitative_grade?: QualitativeGrade;
  observation?: string;
}

export interface SupersedeGradeRequest {
  quantitative_grade?: number;
  qualitative_grade?: QualitativeGrade;
  observation?: string;
  graded_by_employee_id?: string;
  reason: string;
}

export interface VoidGradeBody {
  reason: string;
}

export interface ListGradesParams {
  cursor?: string;
  limit?: number;
  enrollment_id?: string;
  evaluation_id?: string;
  course_subject_id?: string;
}

// ── Term subject results ────────────────────────────────────────────────────

export interface EnrollmentSummaryForResult {
  id: string;
  student_id: string;
}

export interface TermResultResponse {
  id: string;
  enrollment_id: string;
  course_subject_id: string;
  term_id: string;
  quantitative_final: string | null;
  qualitative_final: QualitativeGrade | null;
  calculated_at: string;
  closed_at: string | null;
  closed_by_employee_id: string | null;
  enrollment: EnrollmentSummaryForResult | null;
  course_subject: CourseSubjectEvalSummary | null;
  term: TermEvalSummary | null;
  via_homeroom_view: boolean;
}

export interface CreateTermResultRequest {
  enrollment_id: string;
  course_subject_id: string;
  term_id: string;
  quantitative_final?: number;
  qualitative_final?: QualitativeGrade;
  closed_by_employee_id?: string;
}

export interface ListTermResultsParams {
  cursor?: string;
  limit?: number;
  enrollment_id?: string;
  course_subject_id?: string;
  term_id?: string;
}

// ── Gradebook (matriz agregada, Iter 22) ──────────────────────────────────

/// Resumen enriquecido de `course_subject` para la grilla del gradebook.
/// Trae `course_section`, `subject_name`, `grading_scale` y `course_stage`
/// para que el cliente renderice la matriz sin joins adicionales.
export interface CourseSubjectGradebookSummary {
  id: string;
  course_id: string;
  subject_id: string;
  course_section: string;
  subject_name: string;
  grading_scale: GradingScale | string;
  course_stage: AcademicStage | string;
}

/// Resumen de `enrollment` para la columna "estudiante" del gradebook.
export interface GradebookEnrollmentSummary {
  id: string;
  student_id: string;
  student_code: string | null;
  student_first_names: string | null;
  student_last_names: string | null;
  status: string;
}

/// Query params para `GET /api/v1/gradebook`.
export interface GradebookQuery {
  course_subject_id: string;
  term_id: string;
}

/// Respuesta agregada del gradebook. Una sola carga que devuelve todo
/// lo necesario para renderizar la matriz `(evaluaciones × estudiantes)`.
/// Ver ADR-0011 + propuesta `0005-gradebook-entry-surface.md`.
export interface GradebookResponse {
  course_subject: CourseSubjectGradebookSummary;
  term: TermEvalSummary;
  evaluations: EvaluationResponse[];
  enrollments: GradebookEnrollmentSummary[];
  grades: GradeResponse[];
  term_result: TermResultResponse | null;
}

/// Respuesta del endpoint `GET /api/v1/my-scope`. Lista los
/// `course_subjects` que el solicitante tiene en su `TeacherScope` con
/// sus lapsos disponibles y las etapas presentes en el alcance. Es la
/// pieza que el banner stage-aware y el picker del gradebook consumen.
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

// ── Errores de dominio (ADR-0011) ───────────────────────────────────────

/// Códigos de error estables introducidos por ADR-0011. El cliente los
/// usa para mostrar mensajes localizados y reintentar la acción.
export type GradingErrorCode =
  | 'scale_mismatch'
  | 'evaluation_not_published'
  | 'forbidden_homeroom_only'
  | 'term_result_teacher_forbidden';

export interface GradingError extends Error {
  code: GradingErrorCode | string;
}
