
function isRecord(value: unknown): value is Record<string, unknown> {
  return typeof value === 'object' && value !== null;
}

export function getApiErrorStatus(err: unknown): number | null {
  if (!isRecord(err)) {
    return null;
  }
  const status = err['status'];
  return typeof status === 'number' ? status : null;
}

export function getApiErrorCode(err: unknown): string | null {
  if (!isRecord(err)) {
    return null;
  }
  const outer = err['error'];
  if (typeof outer === 'string' && outer.length > 0) {
    return outer;
  }
  if (isRecord(outer)) {
    const code = outer['error'];
    if (typeof code === 'string' && code.length > 0) {
      return code;
    }
  }
  return null;
}

export const OFFLINE_ERROR_MESSAGE =
  'No se pudo conectar con el servidor del plantel. Verifica tu conexión a la red local e inténtalo de nuevo.';

export function getApiErrorMessage(err: unknown, fallback: string): string {
  if (getApiErrorStatus(err) === 0) {
    return OFFLINE_ERROR_MESSAGE;
  }
  if (!isRecord(err)) {
    return fallback;
  }
  const outer = err['error'];
  if (isRecord(outer)) {
    const description = outer['description'];
    if (typeof description === 'string' && description.trim().length > 0) {
      return description;
    }
    const message = outer['message'];
    if (typeof message === 'string' && message.trim().length > 0) {
      return message;
    }
  }
  const message = err['message'];
  if (typeof message === 'string' && message.trim().length > 0) {
    return message;
  }
  return fallback;
}

export const TEST_SESSION_STORAGE_KEY = 'stellaria.session.v1';

export function resetTestSession(session?: { clear(): void } | null): void {
  session?.clear();
  if (typeof sessionStorage !== 'undefined') {
    sessionStorage.removeItem(TEST_SESSION_STORAGE_KEY);
  }
}
