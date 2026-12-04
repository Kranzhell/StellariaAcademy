
export interface Page<T> {
  items: T[];
  page: number;
  page_size: number;
  total_pages: number;
  total_items: number;
}

export type DocumentType = 'V' | 'E' | 'P';
export type GenderType = 'male' | 'female' | 'other' | 'unspecified';
export type EmployeeType = 'director' | 'coordinator' | 'teacher' | 'administrative';
export type GuardianRelationship =
  | 'mother'
  | 'father'
  | 'grandparent'
  | 'sibling'
  | 'tutor'
  | 'other';

export interface PersonInput {
  first_names: string;
  last_names: string;
  document_type?: DocumentType;
  document_number?: string;
  birth_date?: string;
  gender?: GenderType;
  address?: string;
  phone?: string;
  email?: string;
}

export interface PersonResponse {
  id: string;
  first_names: string;
  last_names: string;
  document_type: DocumentType | null;
  document_number: string | null;
  birth_date: string | null;
  gender: GenderType;
  address: string | null;
  phone: string | null;
  email: string | null;
}

export interface CreateEmployeeRequest {
  person_id?: string;
  person?: PersonInput;
  employee_code?: string;
  employee_type: EmployeeType;
  position?: string;
  specialty?: string;
  hired_on?: string;
}

export interface EmployeeResponse {
  id: string;
  person_id: string;
  employee_code: string | null;
  employee_type: EmployeeType;
  position: string | null;
  specialty: string | null;
  hired_on: string | null;
  ended_on: string | null;
  person: PersonResponse;
  has_user?: boolean;
  user_active?: boolean;
}

export interface CreateStudentRequest {
  person_id?: string;
  person?: PersonInput;
  student_code?: string;
  admission_date?: string;
}

export interface StudentResponse {
  id: string;
  person_id: string;
  student_code: string | null;
  admission_date: string | null;
  exit_date: string | null;
  person: PersonResponse;
  current_course?: CourseRef | null;
  primary_guardian?: PrimaryGuardianRef | null;
}

export interface CourseRef {
  id: string;
  level_name: string;
  section: string;
}

export interface PrimaryGuardianRef {
  id: string;
  first_names: string;
  last_names: string;
  relationship: GuardianRelationship;
  document_number: string | null;
}

export interface CreateGuardianRequest {
  person_id?: string;
  person?: PersonInput;
  occupation?: string;
}

export interface GuardianResponse {
  id: string;
  person_id: string;
  occupation: string | null;
  person: PersonResponse;
}

export interface UpdatePersonRequest {
  first_names?: string;
  last_names?: string;
  document_type?: DocumentType;
  document_number?: string;
  birth_date?: string | null;
  gender?: GenderType;
  address?: string;
  phone?: string;
  email?: string;
}

export interface UpdateEmployeeRequest {
  employee_code?: string;
  employee_type?: EmployeeType;
  position?: string;
  specialty?: string;
  hired_on?: string;
  ended_on?: string | null;
}

export interface UpdateStudentRequest {
  student_code?: string;
  admission_date?: string | null;
  exit_date?: string | null;
}

export interface UpdateGuardianRequest {
  occupation?: string;
}

export interface LinkGuardianRequest {
  guardian_id: string;
  relationship: GuardianRelationship;
  is_primary?: boolean;
  can_pick_up?: boolean;
  receives_notifications?: boolean;
}

export interface EmployeeProfileRef {
  id: string;
  employee_code: string | null;
  employee_type: EmployeeType;
  position: string | null;
}

export interface StudentProfileRef {
  id: string;
  student_code: string | null;
}

export interface GuardianProfileRef {
  id: string;
  occupation: string | null;
}

export interface PersonProfilesResponse {
  employee: EmployeeProfileRef | null;
  student: StudentProfileRef | null;
  guardian: GuardianProfileRef | null;
}

export interface StudentGuardianResponse {
  id: string;
  student_id: string;
  guardian_id: string;
  relationship: GuardianRelationship;
  is_primary: boolean;
  can_pick_up: boolean;
  receives_notifications: boolean;
}


export interface ListPeopleParams {
  page?: number;
  page_size?: number;
}

export interface ListEmployeesParams {
  page?: number;
  page_size?: number;
  employee_type?: EmployeeType;
  q?: string;
}

export interface ListStudentsParams {
  page?: number;
  page_size?: number;
  q?: string;
  school_year_id?: string;
  course_id?: string;
  enrollment_status?: 'enrolled' | 'unenrolled';
}

export interface ListGuardiansParams {
  page?: number;
  page_size?: number;
  q?: string;
}

export interface ListStudentGuardiansParams {
  page?: number;
  page_size?: number;
}


export interface PersonSearchHit extends PersonResponse {
  profiles: PersonProfilesResponse;
  linked_students_count: number;
}

export interface PeopleSearchParams {
  document_type?: DocumentType;
  document_number?: string;
  q?: string;
}

export interface FullGuardianInput {
  person_id?: string;
  guardian_id?: string;
  person?: PersonInput;
  occupation?: string;
  relationship: GuardianRelationship;
  is_primary: boolean;
  can_pick_up: boolean;
  receives_notifications: boolean;
}

export interface CreateStudentFullRequest {
  student: {
    person_id?: string;
    person?: PersonInput;
    student_code?: string;
    admission_date?: string;
  };
  guardians: FullGuardianInput[];
  enrollment: {
    course_id: string;
    enrollment_date?: string;
  } | null;
}

export interface CreateStudentFullResponse<TStudent = StudentResponse, TLink = StudentGuardianResponse, TEnrollment = unknown> {
  student: TStudent;
  guardians: TLink[];
  enrollment: TEnrollment | null;
}

export interface AccountInput {
  username: string;
  email: string;
}

export interface CreateEmployeeFullRequest {
  employee: CreateEmployeeRequest;
  account: AccountInput | null;
}

export interface CreateEmployeeFullResponse<TUser = unknown> {
  employee: EmployeeResponse;
  user: TUser | null;
  temporary_password: string | null;
}
