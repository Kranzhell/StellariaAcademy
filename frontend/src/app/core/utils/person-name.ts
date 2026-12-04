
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
