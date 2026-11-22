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

/** Mensaje canónico cuando no hay respuesta HTTP (red LAN caída / CORS). */
export const OFFLINE_ERROR_MESSAGE =
  'No se pudo conectar con el servidor del plantel. Verifica tu conexión a la red local e inténtalo de nuevo.';

/**
 * Texto legible del backend o `fallback` cuando no hay descripción.
 * Prefiere `description` (contrato Loco) y luego `message` para tolerar
 * cuerpos crudos que usan esa clave.
 *
 * status 0 = el navegador no obtuvo respuesta: Angular rellena `message` con
 * «Http failure response for …» en inglés, que no debe filtrarse al usuario.
 * Se devuelve el mensaje canónico en español ANTES de mirar `err.message`.
 */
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

// =============================================================================
// Helper SOLO para tests
// =============================================================================
/** Clave de `sessionStorage` usada por `SessionService` (`stellaria.session.v1`). */
export const TEST_SESSION_STORAGE_KEY = 'stellaria.session.v1';

/**
 * Limpia la sesión persistida y, si se recibe la instancia inyectada, también
 * el estado en memoria de `SessionService` (`token`/`user`/`expiresAt`).
 *
 * El spec `features/grading/report-card/report-card.component.spec.ts` debe
 * invocarlo en `beforeEach`, antes de crear el `TestBed`, para que un spec
 * anterior no filtre su sesión por `sessionStorage` y altere el alcance
 * docente del boletín (flaky por sesión residual).
 *
 * Uso recomendado:
 * ```ts
 * beforeEach(() => resetTestSession(TestBed.inject(SessionService)));
 * // o, antes del TestBed:
 * beforeEach(() => resetTestSession());
 * ```
 */
export function resetTestSession(session?: { clear(): void } | null): void {
  session?.clear();
  if (typeof sessionStorage !== 'undefined') {
    sessionStorage.removeItem(TEST_SESSION_STORAGE_KEY);
  }
}
