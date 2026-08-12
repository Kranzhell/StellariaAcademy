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
// =============================================================================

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
