// =============================================================================
// Contrato de errores HTTP
// =============================================================================
// `errorInterceptor` reemplaza el `HttpErrorResponse` por
// `{ status, error: <code>, message: <description> }`. Para que los
// componentes no dependan de la forma exacta (y sigan funcionando con
// `HttpErrorResponse` crudo en tests o si el interceptor cambia), estos
// helpers normalizan las tres formas posibles:
//
//   1. Interceptor:   { status, error: 'course_capacity_exceeded', message: '…' }
//   2. HttpErrorResponse crudo: { status, error: { error, description } }
//   3. Cualquier otro error:    sin code/message → fallback del componente.
// =============================================================================

function isRecord(value: unknown): value is Record<string, unknown> {
  return typeof value === 'object' && value !== null;
}

/** HTTP status si está disponible (404 se distingue de 403/500 en detalles). */
export function getApiErrorStatus(err: unknown): number | null {
  if (!isRecord(err)) {
    return null;
  }
  const status = err['status'];
  return typeof status === 'number' ? status : null;
}

/** Código estable del backend (`validation_error`, `course_capacity_exceeded`, …). */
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

/**
 * Texto legible del backend o `fallback` cuando no hay descripción.
 * Prefiere `description` (contrato Loco) y luego `message` para tolerar
 * cuerpos crudos que usan esa clave.
 */
export function getApiErrorMessage(err: unknown, fallback: string): string {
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
