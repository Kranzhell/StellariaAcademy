// =============================================================================
// Academic Calendar DTOs
// =============================================================================
// Espejo de `backend/src/modules/academic_calendar/dto.rs`. Mantener sincronizado
// cuando el backend anada o cambie campos.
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
  code: string;
  name: string;
  start_date: string;
  end_date: string;
  is_current?: boolean;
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
}

export interface CreateAcademicTermRequest {
  term_number: number;
  name?: string;
  start_date: string;
  end_date: string;
  is_open?: boolean;
  force_open?: boolean;
}

export interface ListAcademicTermsParams {
  cursor?: string;
  limit?: number;
}

// ── Academic levels ──────────────────────────────────────────────────────────

export interface AcademicLevelResponse {
  id: string;
  level_number: number;
  name: string;
  stage: string;
  default_grading_scale: string;
}

export interface CreateAcademicLevelRequest {
  level_number: number;
  name: string;
  stage: string;
  default_grading_scale: string;
}

export interface ListAcademicLevelsParams {
  cursor?: string;
  limit?: number;
}
