
export interface Page<T> {
  items: T[];
  page: number;
  page_size: number;
  total_pages: number;
  total_items: number;
}


export type AcademicStage = 'preschool' | 'primary';
export type GradingRegime = 'descriptive' | 'qualitative_primary';

export const STAGE_LABEL: Readonly<Record<AcademicStage, string>> = {
  preschool: 'Preescolar',
  primary: 'Primaria',
};

export const STAGE_TONE: Readonly<Record<AcademicStage, string>> = {
  preschool: 'bg-(--stl-info-bg) text-(--stl-info)',
  primary: 'bg-(--stl-info-bg) text-(--stl-info)',
};

export const GRADING_REGIME_LABEL: Readonly<Record<GradingRegime, string>> = {
  descriptive: 'Descriptiva (Preescolar)',
  qualitative_primary: 'Cualitativa E/B/R/A (Primaria)',
};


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
  q?: string;
  is_specialty?: boolean;
  stage?: AcademicStage | string;
}


export interface SchoolYearSummary {
  id: string;
  code: string;
  name: string;
  status?: string;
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
  enrolled_count?: number;
  grading_regime: GradingRegime | string;
  school_year: SchoolYearSummary | null;
  academic_level: AcademicLevelSummary;
  homeroom_teacher: EmployeeSummary | null;
  assistant_teacher_id?: string | null;
  assistant_teacher?: EmployeeSummary | null;
  substitute_teacher_id?: string | null;
  substitute_teacher?: EmployeeSummary | null;
  copied_from_course_id?: string | null;
  copied_course_subjects?: number;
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
  q?: string;
  school_year_id?: string;
  academic_level_id?: string;
  homeroom_teacher_id?: string;
}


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
  grading_regime: GradingRegime | string;
  subject: SubjectSummary;
}

export interface ListCourseSubjectsParams {
  page?: number;
  page_size?: number;
}


export type TeacherAssignmentRole = 'primary' | 'co_teacher' | 'assistant' | 'substitute';
export type TeacherAssignmentStatus = 'active' | 'inactive';
export type EmployeeType = 'teacher' | 'administrative' | 'director' | 'coordinator';

export interface CourseSubjectSummary {
  id: string;
  course_id: string;
  subject_id: string;
  subject_name: string | null;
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
  q?: string;
  course_subject_id?: string;
  employee_id?: string;
}


export interface SpecialistAssignmentResponse {
  subject: SubjectSummary;
  employee: EmployeeSummary;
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
  q?: string;
  school_year_id?: string;
}

export interface DeleteSpecialistAssignmentParams {
  school_year_id: string;
  subject_id: string;
  employee_id: string;
}

export interface AvailableTeachersParams {
  school_year_id: string;
  for?: 'homeroom' | 'assistant' | 'substitute' | 'specialist';
  exclude_course_id?: string;
}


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
  active: 'bg-(--stl-info-bg) text-(--stl-info)',
  withdrawn: 'bg-(--stl-sunken) text-(--stl-ink-muted)',
  transferred: 'bg-(--stl-sunken) text-(--stl-ink-muted)',
  promoted: 'bg-(--stl-info-bg) text-(--stl-info)',
  repeating: 'bg-(--stl-sunken) text-(--stl-ink-muted)',
  graduated: 'bg-(--stl-info-bg) text-(--stl-info)',
  cancelled: 'bg-(--stl-danger-bg) text-(--stl-danger)',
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
  academic_level_name: string | null;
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

export interface CreateEnrollmentInput {
  student_id: string;
  course_id: string;
  school_year_id?: string;
  enrollment_date?: string;
}

export interface ChangeSectionInput {
  course_id: string;
}

export interface UpdateEnrollmentStatusInput {
  status: EnrollmentStatus;
  withdrawal_date?: string;
  reason?: string;
}

export interface PromoteBatchInput {
  source_course_id: string;
  target_course_id: string;
  enrollment_ids: string[];
}

export interface PromoteBatchResponse {
  created: number;
  skipped_already_enrolled: number;
  skipped_graduated: number;
  skipped_ineligible: number;
  skipped_unselected: number;
  created_enrollment_ids: string[];
}

export interface ListEnrollmentsParams {
  page?: number;
  page_size?: number;
  q?: string;
  student_id?: string;
  school_year_id?: string;
  course_id?: string;
  status?: EnrollmentStatus;
}


