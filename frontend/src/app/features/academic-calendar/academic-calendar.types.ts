// =============================================================================
// Academic Calendar DTOs
// =============================================================================
// Espejo de `backend/src/views/academic_calendar.rs`. Contrato HTTP nuevo:
//   * Paginación Loco: `page` / `page_size` con metadata aplanada.
//   * Errores `ErrorDetail`: { error, description }.
//   * Año escolar: code/name autogenerados ("2026-2027" / "Año Escolar
//     2026-2027"); estado unidireccional planned → active → closed.
//   * 3 lapsos autogenerados con el año; solo se editan fechas y apertura.
//   * 15 niveles sembrados; solo se habilita/deshabilita `is_active`.
// =============================================================================

export interface Page<T> {
  items: T[];
  page: number;
  page_size: number;
  total_pages: number;
  total_items: number;
}

// ── School years ────────────────────────────────────────────────────────────

export type SchoolYearStatus = 'planned' | 'active' | 'closed';

export interface SchoolYearResponse {
  id: string;
  code: string;
  name: string;
  start_date: string;
  end_date: string;
  status: SchoolYearStatus;
  /** Conteos agregados de lapsos del año (0/0 si aún no tiene). */
  term_count: number;
  open_terms: number;
}

export interface CreateSchoolYearRequest {
  /** Año natural de inicio (ej. 2026 → "2026-2027" / "Año Escolar 2026-2027"). */
  year_start: number;
  /** Opcional. Default del backend: 1 de septiembre del año de inicio. */
  start_date?: string;
  /** Opcional. Default del backend: 31 de julio del año siguiente. */
  end_date?: string;
}

export interface UpdateSchoolYearRequest {
  start_date?: string;
  end_date?: string;
  /** Solo transiciones unidireccionales: planned → active → closed. */
  status?: Extract<SchoolYearStatus, 'active' | 'closed'>;
}

export interface ListSchoolYearsParams {
  page?: number;
  page_size?: number;
  /** Bloque 3: filtro opcional `planned|active|closed`. */
  status?: 'planned' | 'active' | 'closed';
}

// ── Academic terms ──────────────────────────────────────────────────────────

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

/**
 * Impacto real del cierre de un lapso (Bloque 5 / D2).
 * Espejo de `GET /school-years/{year_id}/terms/{term_id}/close-impact`.
 * El backend calcula las cifras antes de cualquier escritura; el cliente nunca
 * inventa valores ni abre la confirmación si esta consulta falla.
 */
export interface TermCloseImpactResponse {
  draft_evaluations: number;
  primary_subjects_to_consolidate: number;
  enrollments_without_result: number;
}

/**
 * Impacto real de cerrar un año escolar (ADR-0025). Espejo de
 * `GET /school-years/{id}/close-impact`. Solo lectura: el backend calcula
 * las cifras y la proyección antes de cualquier PATCH irreversible.
 */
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
  /** Hasta 10 entradas; `total_unresolved` puede ser mayor. */
  unresolved_enrollments: YearCloseUnresolvedEnrollment[];
  projected: {
    promoted: number;
    repeating: number;
    graduated: number;
    unresolved: number;
  };
}

/** Resultado de la consolidación anual idempotente de un año escolar. */
export interface AnnualConsolidationResponse {
  calculated: number;
  skipped: number;
}

// ── Clonación de estructura (ADR-0026) ─────────────────────────────────────

/** Opciones compartidas por la vista previa y la clonación. */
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

/** Espejo de `GET /school-years/{id}/clone-structure/preview`. Solo lectura. */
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

/** Espejo de `POST /school-years/{id}/clone-structure`. */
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

// ── Promoción de año completo (ADR-0027) ───────────────────────────────────

/** Re-mapeado individual revisado en la tabla de la vista previa. */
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
  /** `same_section` | `unique_section` | `balanced` | `override`. */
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

// ── Academic levels ─────────────────────────────────────────────────────────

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

// ── Helpers de presentación (lado del cliente) ─────────────────────────────

/** Etiqueta legible en español para una etapa académica. */
export const STAGE_LABEL: Readonly<Record<AcademicStage, string>> = {
  preschool: 'Preescolar',
  primary: 'Primaria',
};

/** Etiqueta legible en español para un régimen de calificación. */
export const GRADING_REGIME_LABEL: Readonly<Record<GradingRegime, string>> = {
  descriptive: 'Descriptivo (preescolar)',
  qualitative_primary: 'Cualitativo E/B/R/A (primaria)',
};

/** Etiqueta legible en español para el estado de un año escolar. */
export const SCHOOL_YEAR_STATUS_LABEL: Readonly<
  Record<SchoolYearStatus, string>
> = {
  planned: 'Planificado',
  active: 'Vigente',
  closed: 'Cerrado',
};

/** Etiqueta de selector: planificados y cerrados se distinguen claramente. */
export function schoolYearOptionLabel(
  year: Pick<SchoolYearResponse, 'name' | 'status'>,
): string {
  const suffix = year.status === 'closed' ? ' (Cerrado)' : year.status === 'planned' ? ' (Planificado)' : '';
  return `${year.name}${suffix}`;
}
