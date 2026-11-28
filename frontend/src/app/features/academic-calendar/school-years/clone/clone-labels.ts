// =============================================================================
// Traducción de los motivos devueltos por `plan_clone` (ADR-0026).
// =============================================================================
// El backend reporta códigos estables en `reason`; la UI nunca debe mostrar
// `snake_case`. Un código desconocido se degrada a una frase legible.
// =============================================================================

const REASON_LABEL: Readonly<Record<string, string>> = {
  inactive: 'ya no está activo en el plantel',
  not_eligible: 'no habilitado para docencia',
  already_assigned_in_year: 'ya tiene otro cargo en el año destino',
  specialty_already_assigned_in_year: 'otro docente imparte esa especialidad en el año destino',
  already_exists: 'esa sección ya existe en el año destino',
  unique_section_conflict: 'la sección Única solo puede existir sin otras secciones',
};

const ROLE_LABEL: Readonly<Record<string, string>> = {
  homeroom: 'Docente Guía',
  assistant: 'Auxiliar',
  substitute: 'Suplente',
  specialist: 'Especialista',
};

export function cloneReasonLabel(reason: string): string {
  return REASON_LABEL[reason] ?? 'ya estaba registrado en el año destino';
}

export function cloneRoleLabel(role: string): string {
  return ROLE_LABEL[role] ?? 'Docente';
}
