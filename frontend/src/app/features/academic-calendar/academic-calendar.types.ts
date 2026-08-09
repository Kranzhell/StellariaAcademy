// =============================================================================
// Academic Calendar DTOs
// =============================================================================
// Espejo de `backend/src/modules/academic_calendar/dto.rs`. Mantener sincronizado
// cuando el backend anada o cambie campos.
//
// Convenciones del sistema educativo venezolano (Iteración 6, ADR-0007):
//   * Año escolar: 1 sep → 31 jul, name "YYYY-ZZZZ", code "SY{YYYY}".
//   * 3 lapsos oficiales por año (term_number ∈ 1..=3).
//   * Etapas oficiales: preschool, primary, high_school.
//   * Escalas: quantitative_1_20, qualitative_letters_a_e,
//     qualitative_descriptive_ebra.
// =============================================================================

export interface Page<T> {
  items: T[];
  next_cursor: string | null;
}

// ── School years ────────────────────────────────────────────────────────────────

export interface SchoolYearResponse {
  id: string;
  code: string;
  name: string;
  start_date: string;
  end_date: string;
  is_current: boolean;
  is_archived: boolean;
}

export interface CreateSchoolYearRequest {
  /** Año natural de inicio (ej. 2025 → name "2025-2026", code "SY2025"). */
  year_start: number;
  /** Opcional. Default: 1 de septiembre del año de inicio. */
  start_date?: string;
  /** Opcional. Default: 31 de julio del año siguiente. */
  end_date?: string;
  /**
   * Forzar el flag de año vigente. Si se omite, el servicio decide en función
   * de si la fecha actual cae dentro del rango.
   */
  override_is_current?: boolean | null;
}

export interface UpdateSchoolYearRequest {
  start_date?: string;
  end_date?: string;
  is_current?: boolean | null;
  is_archived?: boolean;
}

export interface ListSchoolYearsParams {
  cursor?: string;
  limit?: number;
}

// ── Academic terms ────────────────────────────────────────────────────────────

export interface AcademicTermResponse {
  id: string;
  school_year_id: string;
  term_number: number;
  name: string | null;
  start_date: string;
  end_date: string;
  is_open: boolean;
  force_open: boolean;
  is_default: boolean;
}

export interface CreateAcademicTermRequest {
  term_number: number;
  name?: string;
  start_date: string;
  end_date: string;
  is_open?: boolean;
  force_open?: boolean;
  is_default?: boolean;
}

export interface UpdateAcademicTermRequest {
  name?: string;
  start_date?: string;
  end_date?: string;
  is_open?: boolean;
  force_open?: boolean;
}

export interface ListAcademicTermsParams {
  cursor?: string;
  limit?: number;
}

// ── Academic levels ──────────────────────────────────────────────────────────

export type AcademicStage =
  | 'preschool'
  | 'primary'
  | 'high_school';

export type GradingScale =
  | 'quantitative_1_20'
  | 'qualitative_letters_a_e'
  | 'qualitative_descriptive_ebra';

export interface AcademicLevelResponse {
  id: string;
  level_number: number;
  name: string;
  stage: AcademicStage;
  default_grading_scale: GradingScale;
  stage_order: number;
  is_active: boolean;
}

export interface CreateAcademicLevelRequest {
  level_number: number;
  name: string;
  stage: AcademicStage | string;
  default_grading_scale: GradingScale | string;
}

export interface ListAcademicLevelsParams {
  cursor?: string;
  limit?: number;
}

// ── Helpers de presentación (lados del cliente) ─────────────────────────────

/** Etiqueta legible en español para una etapa académica. */
export const STAGE_LABEL: Readonly<Record<AcademicStage, string>> = {
  preschool: 'Preescolar',
  primary: 'Primaria',
  high_school: 'Bachillerato',
};

/** Etiqueta legible en español para una escala de calificación. */
export const GRADING_SCALE_LABEL: Readonly<Record<GradingScale, string>> = {
  quantitative_1_20: 'Numérica 1–20',
  qualitative_letters_a_e: 'Letras A–E',
  qualitative_descriptive_ebra: 'Cualitativa descriptiva (E/B/R/A)',
};
