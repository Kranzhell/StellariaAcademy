// =============================================================================
// Scheduling DTOs
// =============================================================================
// Espejo de `backend/src/modules/scheduling/dto.rs`. Mantener sincronizado
// cuando el backend añada o cambie campos.
//
// Iteración 16: write MVP. Cubre classrooms y schedule_slots con POST/PATCH/
// DELETE. Incluye types auxiliares para la UI (Create/Update inputs).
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

export interface CreateClassroomInput {
  code: string;
  name?: string;
  capacity?: number;
}

export interface UpdateClassroomInput {
  code?: string;
  name?: string | null;
  capacity?: number | null;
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

export interface CreateScheduleSlotInput {
  school_year_id: string;
  term_id?: string;
  course_id: string;
  course_subject_id: string;
  teacher_assignment_id: string;
  classroom_id?: string;
  day_of_week: number;
  starts_at: string;
  ends_at: string;
}

export interface UpdateScheduleSlotInput {
  term_id?: string | null;
  classroom_id?: string | null;
  day_of_week?: number;
  starts_at?: string;
  ends_at?: string;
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

// ── Mensajes localized de errores EXCLUDE GIST ──────────────────────

/** Mapea los códigos estables del backend a copy localized es-VE. Usado
 * por la UI para mostrar mensajes claros cuando un schedule_slot viola
 * una de las 3 EXCLUDE USING gist del esquema. */
export const SCHEDULE_OVERLAP_COPY: Readonly<Record<string, string>> = {
  schedule_course_overlap: 'Ya hay un bloque horario que se solapa con este para el mismo curso.',
  schedule_teacher_overlap: 'El docente ya tiene un bloque horario que se solapa con este.',
  schedule_classroom_overlap: 'El aula ya está reservada para un bloque que se solapa con este.',
  schedule_conflict: 'Conflicto de horario no especificado.',
};

export function scheduleOverlapCopy(code: string): string {
  return SCHEDULE_OVERLAP_COPY[code] ?? code;
}
