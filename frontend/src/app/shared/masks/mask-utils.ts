// Utilidades compartidas por las directivas de formato: agrupan miles y
// reubican el cursor teniendo en cuenta los separadores insertados.

/** `14820310` → `14.820.310`. */
export function formatThousands(digits: string): string {
  return digits.replace(/\B(?=(\d{3})+(?!\d))/g, '.');
}

/**
 * Calcula la nueva posición del cursor tras insertar separadores.
 * `raw` es el texto antes de formatear y `formatted` el resultado.
 * `significant` identifica los caracteres que cuentan para el usuario
 * (normalmente los dígitos).
 */
export function caretAfterFormat(
  raw: string,
  formatted: string,
  caret: number,
  significant: RegExp,
): number {
  const before = raw.slice(0, caret);
  const global = new RegExp(
    significant.source,
    significant.flags.includes('g') ? significant.flags : `${significant.flags}g`,
  );
  const count = (before.match(global) ?? []).length;
  if (count === 0) {
    return formatted.match(/^[^\d]*/)?.[0].length ?? 0;
  }
  let seen = 0;
  for (let i = 0; i < formatted.length; i += 1) {
    if (significant.test(formatted[i] ?? '')) {
      seen += 1;
      if (seen === count) {
        let pos = i + 1;
        while (pos < formatted.length && !significant.test(formatted[pos] ?? '')) {
          pos += 1;
        }
        return pos;
      }
    }
  }
  return formatted.length;
}

/** Escribe el texto formateado y restaura el caret sin perder la edición a mitad. */
export function applyFormatted(
  input: HTMLInputElement,
  raw: string,
  formatted: string,
  caret: number,
  significant: RegExp,
): void {
  input.value = formatted;
  // Los inputs `type="number"` no admiten selectionRange en el DOM.
  if (input.type === 'number') return;
  const pos = caretAfterFormat(raw, formatted, caret, significant);
  input.setSelectionRange(pos, pos);
}
