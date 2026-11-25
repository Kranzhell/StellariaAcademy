// =============================================================================
// Scheduling DTOs
// =============================================================================
// Contrato del backend Loco: paginación `page`/`page_size` y bloques donde
// `school_year_id` y `teacher_employee_id` se derivan del curso y de la
// asignación docente. Aulas retiradas en ADR-0022.
// Mantener sincronizado con `backend/src/views/scheduling.rs`.
// =============================================================================

export interface Page<T> {
  items: T[];
  page: number;
  page_size: number;
  total_pages: number;
  total_items: number;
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
  /// Nivel académico legible (p. ej. `3.er Año`).
  academic_level_name: string | null;
  /// Año escolar legible.
  school_year_name: string | null;
}

export interface CourseSubjectSlotSummary {
  id: string;
  course_id: string;
  subject_id: string;
  subject_name: string | null;
}

export interface TeacherAssignmentSlotSummary {
  id: string;
  course_subject_id: string;
  employee_id: string;
  role: string;
  status: string;
  first_names: string | null;
  last_names: string | null;
}

export interface ScheduleSlotResponse {
  id: string;
  school_year_id: string;
  term_id: string | null;
  course_id: string;
  course_subject_id: string;
  teacher_assignment_id: string;
  /** Derivado de la asignación docente en el backend. */
  teacher_employee_id: string;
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
}

/**
 * El bloque es anual (`term_id = null`). El año, el docente y el empleado se
 * derivan en el backend; el usuario solo elige curso, materia, día y franja.
 */
export interface CreateScheduleSlotInput {
  course_id: string;
  course_subject_id: string;
  day_of_week: number;
  starts_at: string;
  ends_at: string;
}

export interface UpdateScheduleSlotInput {
  term_id?: string | null;
  day_of_week?: number;
  starts_at?: string;
  ends_at?: string;
}

export interface ListScheduleSlotsParams {
  page?: number;
  page_size?: number;
  /** Búsqueda server-side por día, curso, materia o docente. */
  q?: string;
  school_year_id?: string;
  term_id?: string;
  course_id?: string;
  teacher_employee_id?: string;
  day_of_week?: number;
}

// ── Mensajes localizados de errores de horarios ─────────────────────────

/** Mapea los códigos estables del backend a copy localized es-VE. */
export const SCHEDULE_ERROR_COPY: Readonly<Record<string, string>> = {
  course_schedule_conflict:
    'Ya hay un bloque horario que se solapa con este para el mismo curso.',
  teacher_schedule_conflict: 'El docente ya tiene un bloque horario que se solapa con este.',
  teacher_assignment_not_active: 'La materia no tiene un docente asignado activo.',
  school_year_closed: 'El año escolar está cerrado; no se permiten cambios.',
  validation_error: 'Los datos del bloque horario no son válidos.',
};

export function scheduleOverlapCopy(code: string): string {
  return SCHEDULE_ERROR_COPY[code] ?? code;
}
