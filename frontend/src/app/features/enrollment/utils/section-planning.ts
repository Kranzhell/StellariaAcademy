// =============================================================================
// Planificación de secciones
// =============================================================================
// Espejo en TypeScript del algoritmo del backend
// (`backend/src/services/enrollments/sections.rs`). La vista previa del alta es
// solo informativa: el backend calcula la letra definitiva dentro de su
// transacción. La `U` está reservada para la sección única y no se reparte como
// letra (las secciones numeradas son A–T y V–Z).
// =============================================================================

export type SectionPreview =
  | { readonly kind: 'unique' }
  | { readonly kind: 'promote'; readonly current: string; readonly promoted: string; readonly next: string }
  | { readonly kind: 'next'; readonly next: string | null; readonly normalized: string | null };

/** Etiqueta visible de una sección: `U` se muestra como «Única». */
export function sectionLabel(section: string | null | undefined): string {
  if (!section) {
    return '—';
  }
  return section.trim().toUpperCase() === 'U' ? 'Única' : section;
}

/** Calcula la vista previa de la sección que tomará el curso nuevo. */
export function planSectionPreview(sections: readonly string[]): SectionPreview {
  const normalized = sections
    .map((section) => section.trim().toUpperCase())
    .filter((section) => section.length > 0);

  if (normalized.length === 0) {
    return { kind: 'unique' };
  }
  if (normalized.length === 1 && normalized[0] === 'U') {
    return { kind: 'promote', current: 'U', promoted: 'A', next: 'B' };
  }

  const occupied = new Set(
    normalized.filter((section) => /^[A-Z]$/.test(section)),
  );
  let normalizedLegacy: string | null = null;
  if (normalized.includes('U')) {
    const free = firstFree(occupied);
    if (free) {
      normalizedLegacy = free;
      occupied.add(free);
    }
  }

  return {
    kind: 'next',
    next: firstFree(occupied),
    normalized: normalizedLegacy,
  };
}

function firstFree(occupied: ReadonlySet<string>): string | null {
  for (let code = 65; code <= 90; code += 1) {
    const letter = String.fromCharCode(code);
    if (letter !== 'U' && !occupied.has(letter)) {
      return letter;
    }
  }
  return null;
}
