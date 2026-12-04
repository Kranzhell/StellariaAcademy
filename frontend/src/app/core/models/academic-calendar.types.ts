
export interface Page<T> {
  items: T[];
  page: number;
  page_size: number;
  total_pages: number;
  total_items: number;
}


export type SchoolYearStatus = 'planned' | 'active' | 'closed';

export interface SchoolYearResponse {
  id: string;
  code: string;
  name: string;
  start_date: string;
  end_date: string;
  status: SchoolYearStatus;
  term_count: number;
  open_terms: number;
}

export interface CreateSchoolYearRequest {
  year_start: number;
  start_date?: string;
  end_date?: string;
}

export interface UpdateSchoolYearRequest {
  start_date?: string;
  end_date?: string;
  status?: Extract<SchoolYearStatus, 'active' | 'closed'>;
}

export interface ListSchoolYearsParams {
  page?: number;
  page_size?: number;
  status?: 'planned' | 'active' | 'closed';
}


export interface AcademicTermResponse {
  id: string;
  school_year_id: string;
  term_number: number;
  name: string | null;
  start_date: string;
  end_date: string;
  is_open: boolean;
  force_open: boolean;
}

export interface UpdateAcademicTermRequest {
  start_date?: string;
  end_date?: string;
  is_open?: boolean;
  force_open?: boolean;
}

export interface TermCloseImpactResponse {
  draft_evaluations: number;
  primary_subjects_to_consolidate: number;
  enrollments_without_result: number;
}

export interface YearCloseUnresolvedEnrollment {
  enrollment_id: string;
  student_name: string;
  reason: 'missing_term_results' | 'no_valid_grades' | string;
}

export interface YearCloseImpactResponse {
  open_terms: number;
  draft_evaluations: number;
  primary_without_integral: number;
  total_unresolved: number;
  unresolved_enrollments: YearCloseUnresolvedEnrollment[];
  projected: {
    promoted: number;
    repeating: number;
    graduated: number;
    unresolved: number;
  };
}

export interface AnnualConsolidationResponse {
  calculated: number;
  skipped: number;
}


export interface CloneStructureOptions {
  source_school_year_id: string;
  copy_homeroom_team?: boolean;
  copy_specialists?: boolean;
  copy_capacity?: boolean;
}

export interface ClonePlannedCourse {
  source_course_id: string;
  level_id: string;
  level_name: string;
  section: string;
  subjects: number;
}

export interface CloneSkippedCourse {
  source_course_id: string;
  level_id: string;
  level_name: string;
  section: string;
  reason: string;
}

export interface CloneSkippedLevel {
  level_id: string;
  level_name: string;
  courses: number;
}

export interface CloneSkippedTeacher {
  source_course_id: string;
  employee_id: string;
  role: string;
  name: string;
  reason: string;
}

export interface CloneStructurePreviewResponse {
  source_school_year_id: string;
  source_school_year_name: string;
  target_school_year_id: string;
  target_school_year_name: string;
  planned_courses: ClonePlannedCourse[];
  planned_team_members: number;
  planned_specialists: number;
  skipped_existing_courses: CloneSkippedCourse[];
  skipped_inactive_levels: CloneSkippedLevel[];
  skipped_inactive_teachers: CloneSkippedTeacher[];
  skipped_conflicting_teachers: CloneSkippedTeacher[];
  skipped_existing_specialists: number;
}

export interface CloneStructureResponse {
  created_courses: number;
  created_course_subjects: number;
  created_team_members: number;
  created_specialists: number;
  renamed_existing_courses: number;
  created_course_ids: string[];
  skipped_existing_courses: CloneSkippedCourse[];
  skipped_inactive_levels: CloneSkippedLevel[];
  skipped_inactive_teachers: CloneSkippedTeacher[];
  skipped_conflicting_teachers: CloneSkippedTeacher[];
  skipped_existing_specialists: number;
}


export interface PromoteYearOverride {
  enrollment_id: string;
  target_course_id: string;
}

export interface PromoteYearOptions {
  source_school_year_id: string;
  auto_expand_capacity?: boolean;
  mapping_overrides?: PromoteYearOverride[];
}

export interface PromoteYearProposal {
  enrollment_id: string;
  student_id: string;
  student_name: string;
  source_course_id: string;
  source_status: string;
  target_course_id: string;
  mapping: string;
}

export interface PromoteYearOmission {
  enrollment_id: string;
  student_name: string;
  status: string;
  reason: string;
}

export interface PromoteYearCourseSummary {
  course_id: string;
  planned_incoming: number;
  current_active: number;
  max_capacity: number;
  free_slots: number;
  capacity_deficit: number;
  proposed_capacity: number;
  can_auto_expand: boolean;
}

export interface PromoteYearPreviewResponse {
  source_school_year_id: string;
  source_school_year_name: string;
  target_school_year_id: string;
  target_school_year_name: string;
  planned: PromoteYearProposal[];
  skipped: PromoteYearOmission[];
  courses: PromoteYearCourseSummary[];
  planned_count: number;
  skipped_unresolved: number;
  capacity_conflicts: number;
}

export interface PromoteYearResponse {
  created: number;
  skipped_ineligible: number;
  skipped_already_enrolled: number;
  skipped_unresolved: number;
  expanded_courses: string[];
  created_enrollment_ids: string[];
  courses: PromoteYearCourseSummary[];
}


export type AcademicStage = 'preschool' | 'primary';

export type GradingRegime = 'descriptive' | 'qualitative_primary';

export interface AcademicLevelResponse {
  id: string;
  level_number: number;
  name: string;
  stage: AcademicStage;
  grading_regime: GradingRegime;
  stage_order: number;
  is_active: boolean;
}

export interface UpdateAcademicLevelRequest {
  is_active: boolean;
}


export const STAGE_LABEL: Readonly<Record<AcademicStage, string>> = {
  preschool: 'Preescolar',
  primary: 'Primaria',
};

export const GRADING_REGIME_LABEL: Readonly<Record<GradingRegime, string>> = {
  descriptive: 'Descriptivo (preescolar)',
  qualitative_primary: 'Cualitativo E/B/R/A (primaria)',
};

export const SCHOOL_YEAR_STATUS_LABEL: Readonly<
  Record<SchoolYearStatus, string>
> = {
  planned: 'Planificado',
  active: 'Vigente',
  closed: 'Cerrado',
};

export function schoolYearOptionLabel(
  year: Pick<SchoolYearResponse, 'name' | 'status'>,
): string {
  const suffix = year.status === 'closed' ? ' (Cerrado)' : year.status === 'planned' ? ' (Planificado)' : '';
  return `${year.name}${suffix}`;
}
