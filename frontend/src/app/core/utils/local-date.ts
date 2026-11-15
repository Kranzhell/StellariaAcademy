// =============================================================================
// Fechas locales
// =============================================================================
// El backend serializa las columnas `DATE` como `YYYY-MM-DD`. `new Date(iso)`
// las interpreta como medianoche UTC y, al formatearlas en hora local, en
// zonas UTC-negativas (Venezuela, UTC-4) el día visible retrocede uno. Este
// helper descompone la fecha y construye un `Date` en hora local.
//
// Para cadenas con hora (RFC3339, p. ej. `created_at`) se delega en el
// constructor nativo, que sí interpreta correctamente el offset.
// =============================================================================

const DATE_ONLY_RE = /^(\d{4})-(\d{2})-(\d{2})$/;

export function parseLocalDate(iso: string): Date {
  const match = DATE_ONLY_RE.exec(iso);
  if (!match) {
    return new Date(iso);
  }
  const year = Number(match[1]);
  const month = Number(match[2]);
  const day = Number(match[3]);
  return new Date(year, month - 1, day);
}
