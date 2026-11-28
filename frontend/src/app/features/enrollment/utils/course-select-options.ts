import { AcademicStage, CourseResponse, STAGE_LABEL } from '../enrollment.types';
import { sectionLabel } from './section-planning';

import { SelectOption } from '@shared/select/select.component';

// =============================================================================
// Selector de cursos agrupado por etapa
// =============================================================================
// Un único formateador para todos los selectores de curso (boletín final,
// planilla/auditoría de calificaciones y horarios). Orden pedagógico:
// etapa → nivel → sección (`Única` → A–Z). Las opciones consecutivas con el
// mismo `group` se renderizan juntas en un `<optgroup>` de `stl-select`.
// =============================================================================

/** Datos mínimos para rotular y agrupar un curso en un selector. */
export interface CourseSelectInput {
  readonly id: string;
  readonly level_name?: string | null;
  readonly stage?: AcademicStage | string | null;
  readonly level_number?: number | null;
  readonly section: string;
  readonly school_year_id?: string | null;
  readonly school_year_name?: string | null;
  readonly school_year_status?: string | null;
}

const STAGE_ORDER: Readonly<Record<string, number>> = { preschool: 0, primary: 1 };

/** El año vigente no necesita apellido: solo se explicitan años no vigentes. */
const YEAR_STATUS_LABEL: Readonly<Record<string, string>> = {
  planned: 'Planificado',
  closed: 'Cerrado',
};

/** Adaptador desde el DTO de `/courses`, que ya trae etapa y año legibles. */
export function courseSelectInput(course: CourseResponse): CourseSelectInput {
  return {
    id: course.id,
    level_name: course.academic_level?.name,
    stage: course.academic_level?.stage,
    level_number: course.academic_level?.level_number,
    section: course.section,
    school_year_id: course.school_year_id,
    school_year_name: course.school_year?.name,
    school_year_status: course.school_year?.status,
  };
}

/** `Única` (U) primero; el resto de secciones en orden alfabético A–Z. */
export function sectionComparator(a: string, b: string): number {
  const aUnique = a.trim().toUpperCase() === 'U';
  const bUnique = b.trim().toUpperCase() === 'U';
  if (aUnique !== bUnique) return aUnique ? -1 : 1;
  return a.localeCompare(b, 'es');
}

/** El año solo entra en la etiqueta del grupo si conviven varios años. */
export function hasMultipleSchoolYears(courses: readonly CourseSelectInput[]): boolean {
  return new Set(courses.map((course) => course.school_year_id ?? '')).size > 1;
}

/** Etiqueta canónica de la etapa (`Preescolar`/`Primaria`), con año opcional. */
export function courseGroupLabel(course: CourseSelectInput, includeYear: boolean): string {
  const stage = String(course.stage ?? 'primary');
  const stageLabel = STAGE_LABEL[stage as AcademicStage] ?? stage;
  if (!includeYear) return stageLabel;

  const name = course.school_year_name?.trim() ?? null;
  const status = course.school_year_status?.trim() ?? null;
  const statusLabel = status && status !== 'active' ? (YEAR_STATUS_LABEL[status] ?? status) : null;
  if (name && statusLabel) return `${stageLabel} · ${name} (${statusLabel})`;
  if (name) return `${stageLabel} · ${name}`;
  if (statusLabel) return `${stageLabel} · ${statusLabel}`;
  return stageLabel;
}

/** Etiqueta de opción: la sección `U` se lee `Única` en toda la app. */
export function courseOptionLabel(course: CourseSelectInput): string {
  const level = course.level_name?.trim() || 'Curso';
  return `${level} · Sección ${sectionLabel(course.section)}`;
}

export interface CourseSelectOptionsConfig {
  /** Fuerza el año en el grupo; por defecto solo si hay varios años escolares. */
  readonly includeSchoolYear?: boolean;
}

/**
 * Opciones de `stl-select` ordenadas y agrupadas. El año se convierte en primer
 * criterio de orden cuando se muestra en el grupo, para que las opciones de un
 * mismo `<optgroup>` sean consecutivas (el componente agrupa por adjetividad).
 */
export function courseSelectOptions(
  courses: readonly CourseSelectInput[],
  config: CourseSelectOptionsConfig = {},
): SelectOption[] {
  const includeYear = config.includeSchoolYear ?? hasMultipleSchoolYears(courses);
  return [...courses]
    .sort((a, b) => {
      if (includeYear) {
        const year = (a.school_year_name ?? a.school_year_id ?? '').localeCompare(
          b.school_year_name ?? b.school_year_id ?? '',
          'es',
        );
        if (year !== 0) return year;
      }
      const stage =
        (STAGE_ORDER[String(a.stage ?? 'primary')] ?? 2) -
        (STAGE_ORDER[String(b.stage ?? 'primary')] ?? 2);
      if (stage !== 0) return stage;
      const level =
        (a.level_number ?? Number.MAX_SAFE_INTEGER) -
        (b.level_number ?? Number.MAX_SAFE_INTEGER);
      if (level !== 0) return level;
      return sectionComparator(a.section, b.section);
    })
    .map((course) => ({
      value: course.id,
      label: courseOptionLabel(course),
      group: courseGroupLabel(course, includeYear),
    }));
}
