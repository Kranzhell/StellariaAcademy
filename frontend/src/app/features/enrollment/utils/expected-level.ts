// =============================================================================
// Progresión oficial (ADR-0025)
// =============================================================================
// Espejo exacto de `backend/src/services/enrollments/progression.rs`:
// 1.er/2.do/3.er Nivel → 1.er…6.to Grado → Egresado. Se compara por
// `(stage, level_number)`, nunca por texto, para no depender de renombrados.
// 6.to Grado no tiene siguiente curso: su destino es el egreso.
// =============================================================================

export interface LevelRef {
  readonly stage: string;
  readonly level_number: number;
}

/** Cadena completa, útil para explicar el aviso en la UI. */
export const PROGRESSION_LABEL =
  '1.er Nivel → 2.do Nivel → 3.er Nivel → 1.er Grado → 2.do Grado → 3.er Grado → 4.to Grado → 5.to Grado → 6.to Grado → Egresado';

/** Siguiente nivel oficial, o `null` si el nivel es terminal (6.º Grado). */
export function nextLevel(level: LevelRef): LevelRef | null {
  const { stage } = level;
  const n = level.level_number;
  if (stage === 'preschool') {
    if (n === 1 || n === 2) return { stage, level_number: n + 1 };
    if (n === 3) return { stage: 'primary', level_number: 1 };
    return null;
  }
  if (stage === 'primary' && n >= 1 && n <= 5) {
    return { stage, level_number: n + 1 };
  }
  return null;
}

export function isSameLevel(a: LevelRef, b: LevelRef): boolean {
  return a.stage === b.stage && a.level_number === b.level_number;
}

/** `true` cuando `target` es exactamente el nivel siguiente de `source`. */
export function isNextLevel(source: LevelRef, target: LevelRef): boolean {
  const next = nextLevel(source);
  return next !== null && isSameLevel(next, target);
}

/** Nivel esperado para una matrícula cerrada: `repeating` repite, el resto avanza. */
export function expectedLevelFor(
  level: LevelRef,
  previousStatus: 'promoted' | 'repeating' | 'graduated',
): LevelRef | null {
  if (previousStatus === 'repeating') return { ...level };
  return nextLevel(level);
}

/** Nombres oficiales sembrados en `m0002`, por `(etapa, número)`. */
const LEVEL_NAMES: Readonly<Record<string, string>> = {
  'preschool:1': '1.er Nivel',
  'preschool:2': '2.do Nivel',
  'preschool:3': '3.er Nivel',
  'primary:1': '1.er Grado',
  'primary:2': '2.do Grado',
  'primary:3': '3.er Grado',
  'primary:4': '4.to Grado',
  'primary:5': '5.to Grado',
  'primary:6': '6.to Grado',
};

/** Etiqueta legible con el nombre real del nivel, nunca «Nivel 3». */
export function levelLabel(level: LevelRef): string {
  return LEVEL_NAMES[`${level.stage}:${level.level_number}`] ?? 'Nivel desconocido';
}
