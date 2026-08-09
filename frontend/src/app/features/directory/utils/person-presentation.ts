// =============================================================================
// Person presentation helpers
// =============================================================================
// Helpers compartidos por los 4 list del feature directory (people,
// employees, students, guardians). Mantienen consistente el render de
// iniciales y color de avatar en cada card.
// =============================================================================

const TONES = [
  'bg-brand-300 text-brand-700',
  'bg-brand-600 text-neutral-0',
  'bg-brand-700 text-neutral-0',
  'bg-brand-500 text-neutral-0',
  'bg-warning-300 text-warning-700',
] as const;

/** Iniciales de un nombre completo (1ra letra de nombres + 1ra letra de
 *  apellidos). Fallback `?` si no hay letras disponibles. */
export function personInitials(firstNames: string, lastNames: string): string {
  const first = (firstNames ?? '').trim().charAt(0).toUpperCase();
  const last = (lastNames ?? '').trim().charAt(0).toUpperCase();
  return `${first}${last}` || '?';
}

/** Clase de Tailwind para el avatar. Hash determinista del nombre
 *  completo para que el mismo usuario siempre vea el mismo tono. */
export function personAvatarTone(firstNames: string, lastNames: string): string {
  const key = `${firstNames ?? ''} ${lastNames ?? ''}`;
  let h = 0;
  for (let i = 0; i < key.length; i++) {
    h = (h * 31 + key.charCodeAt(i)) >>> 0;
  }
  return TONES[h % TONES.length]!;
}