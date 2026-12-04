
const TONES = [
  'bg-(--stl-info-bg) text-(--stl-info)',
  'bg-(--stl-accent-solid) text-(--stl-accent-on)',
  'bg-(--stl-accent-hover) text-(--stl-accent-on)',
  'bg-(--stl-info) text-(--stl-accent-on)',
  'bg-(--stl-sunken) text-(--stl-warning)',
] as const;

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