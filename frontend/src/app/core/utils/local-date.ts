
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
