// =============================================================================
// Scheduling DTOs
// =============================================================================
// Espejo de `backend/src/modules/scheduling/dto.rs`. Mantener sincronizado
// cuando el backend añada o cambie campos.
//
// Iteración 12: read-only MVP. Cubre classrooms y schedule_slots. La
// creación, edición y borrado + las validaciones EXCLUDE GIST se difieren
// a iteraciones futuras; esta iteración solo expone GETs.
// =============================================================================

export interface Page<T> {
  items: T[];
  next_cursor: string | null;
}

// ── Classrooms ───────────────────────────────────────────────────────────

export interface ClassroomResponse {
  id: string;
  code: string;
  name: string | null;
  capacity: number | null;
  created_at: string;
  updated_at: string;
}

export interface ListClassroomsParams {
  cursor?: string;
  limit?: number;
}

// ── Schedule slots ──────────────────────────────────────────────────────

export const DAY_OF_WEEK_LABEL: Readonly<Record<number, string>> = {
  1: 'Lunes',
  2: 'Martes',
  3: 'Miércoles',
  4: 'Jueves',
  5: 'Viernes',
  6: 'Sábado',
  7: 'Domingo',
};

export interface SchoolYearSlotSummary {
  id: string;
  code: string;
  name: string;
}

export interface TermSlotSummary {
  id: string;
  term_number: number;
  name: string | null;
}

export interface CourseSlotSummary {
  id: string;
  section: string;
  school_year_id: string;
  academic_level_id: string;
}

export interface CourseSubjectSlotSummary {
  id: string;
  course_id: string;
  subject_id: string;
}

export interface TeacherAssignmentSlotSummary {
  id: string;
  course_subject_id: string;
  employee_id: string;
  role: string;
  status: string;
}

export interface ClassroomSlotSummary {
  id: string;
  code: string;
  name: string | null;
}

export interface ScheduleSlotResponse {
  id: string;
  school_year_id: string;
  term_id: string | null;
  course_id: string;
  course_subject_id: string;
  teacher_assignment_id: string;
  classroom_id: string | null;
  day_of_week: number;
  starts_at: string;
  ends_at: string;
  created_at: string;
  updated_at: string;
  school_year: SchoolYearSlotSummary | null;
  term: TermSlotSummary | null;
  course: CourseSlotSummary | null;
  course_subject: CourseSubjectSlotSummary | null;
  teacher_assignment: TeacherAssignmentSlotSummary | null;
  classroom: ClassroomSlotSummary | null;
}

export interface ListScheduleSlotsParams {
  cursor?: string;
  limit?: number;
  school_year_id?: string;
  term_id?: string;
  course_id?: string;
  teacher_employee_id?: string;
  classroom_id?: string;
  day_of_week?: number;
}