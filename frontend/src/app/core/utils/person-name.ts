// =============================================================================
// Nombre humano de una persona
// =============================================================================
// Principio de la UI: nunca exponer UUIDs ni campos crudos. El backend envía
// `first_names` / `last_names` por separado; aquí se compone el formato
// "Apellidos, Nombres" usado en listados y detalles.
// =============================================================================

/** Compone "Apellidos, Nombres" tolerando campos nulos o vacíos. */
export function personDisplayName(
  firstNames: string | null | undefined,
  lastNames: string | null | undefined,
  fallback = '—',
): string {
  const first = firstNames?.trim() ?? '';
  const last = lastNames?.trim() ?? '';
  if (last && first) {
    return `${last}, ${first}`;
  }
  if (last) {
    return last;
  }
  if (first) {
    return first;
  }
  return fallback;
}
