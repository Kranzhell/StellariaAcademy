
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

export interface GradingPage<T> extends Page<T> {
  via_homeroom_view: boolean;
}

export type EvaluationStatus = 'draft' | 'published' | 'closed' | 'cancelled';

export type QualitativeEbra = 'E' | 'B' | 'R' | 'A';

export type DescriptiveProgress = 'initiated' | 'in_progress' | 'consolidated';

export type AnnualResultStatus = 'in_progress' | 'promoted' | 'passed' | 'failed';

export type FinalLetter = 'A' | 'B' | 'C' | 'D' | 'E';


export interface CourseSubjectEvalSummary {
  id: string;
  course_id: string;
  subject_id: string;
}

export interface TermEvalSummary {
  id: string;
  term_number: number;
  name: string | null;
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
  auto_publish?: boolean;
}

export interface UpdateEvaluationRequest {
  title?: string;
  description?: string | null;
  teacher_assignment_id?: string | null;
  status?: EvaluationStatus;
}

export interface ListEvaluationsParams {
  term_id?: string;
  status?: EvaluationStatus;
  page?: number;
  page_size?: number;
}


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
  qualitative_ebra: QualitativeEbra | null;
  descriptive_progress: DescriptiveProgress | null;
  observation: string | null;
  graded_at: string;
  voided_at: string | null;
  voided_by_employee_id: string | null;
  void_reason: string | null;
  supersedes_grade_id: string | null;
  evaluation: EvaluationSummaryForGrade | null;
  term?: TermEvalSummary | null;
  student?: EnrollmentStudentSummary | null;
  subject_name?: string | null;
  grading_regime?: GradingRegime | string | null;
  course?: EnrollmentCourseSummary | null;
  via_homeroom_view: boolean;
}

export interface GradeRequest {
  qualitative_ebra?: QualitativeEbra;
  descriptive_progress?: DescriptiveProgress;
  observation?: string;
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


export interface TermResultResponse {
  id: string;
  enrollment_id: string;
  course_subject_id: string;
  term_id: string;
  qualitative_ebra: QualitativeEbra | null;
  descriptive_summary: string | null;
  calculated_at: string;
  closed_at: string | null;
  closed_by_employee_id: string | null;
  term: TermEvalSummary | null;
  student?: EnrollmentStudentSummary | null;
  subject_name?: string | null;
  grading_regime?: GradingRegime | string | null;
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

export interface TermCalculationResponse {
  calculated: number;
  skipped: number;
}


export interface AnnualResultSummary {
  id: string;
  enrollment_id: string;
  course_subject_id: string;
  status: AnnualResultStatus;
  regular_grade: string | null;
  final_letter: FinalLetter | null;
  calculated_at: string;
  closed_at: string | null;
  closed_by_employee_id: string | null;
  student?: EnrollmentStudentSummary | null;
  subject_name?: string | null;
  grading_regime?: GradingRegime | string | null;
  course?: EnrollmentCourseSummary | null;
}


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
  via_homeroom_view: boolean;
}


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
  draft_evaluations: EvaluationResponse[];
  enrollments: GradebookEnrollment[];
  grades: GradeResponse[];
  term_results: TermResultResponse[];
  via_homeroom_view: boolean;
  can_write: boolean;
  school_year_status?: string;
}

export interface MyScopeResponse {
  stages: (AcademicStage | string)[];
  course_subjects: MyScopeCourseSubject[];
  is_homeroom?: boolean;
}

export interface MyScopeCourseSubject {
  id: string;
  course_id: string;
  course_section: string;
  level_name?: string | null;
  subject_id: string;
  subject_name: string;
  course_stage: AcademicStage | string;
  grading_regime: string;
  can_write: boolean;
  school_year_status?: string;
  available_terms: TermEvalSummary[];
}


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


