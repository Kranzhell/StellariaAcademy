// =============================================================================
// Descarga de archivos y errores binarios
// =============================================================================
// Los endpoints PDF responden `application/pdf`, pero cuando fallan devuelven
// `{ error, description }` como JSON dentro de un Blob (responseType: 'blob').
// `errorInterceptor` preserva ese Blob crudo en `raw` para que el componente
// pueda mostrar el mensaje real del backend en lugar de un texto genérico.
// =============================================================================

import { getApiErrorMessage } from '@core/errors/api-error';

export function downloadBlob(blob: Blob, filename: string): void {
  const url = URL.createObjectURL(blob);
  const link = document.createElement('a');
  link.href = url;
  link.download = filename;
  document.body.appendChild(link);
  link.click();
  link.remove();
  URL.revokeObjectURL(url);
}

/** Extrae el nombre de archivo del header `Content-Disposition` del backend. */
export function filenameFromDisposition(value: string | null): string | null {
  if (!value) {
    return null;
  }
  const match = /filename="?([^";]+)"?/i.exec(value);
  return match?.[1]?.trim() ?? null;
}

function isBlob(value: unknown): value is Blob {
  return typeof Blob !== 'undefined' && value instanceof Blob;
}

export async function blobErrorDescription(err: unknown, fallback: string): Promise<string> {
  const errObject = err as { raw?: unknown; error?: unknown } | null;
  // Con `errorInterceptor` el Blob queda en `raw`; sin interceptor (tests o
  // clientes directos) sigue en `error` del HttpErrorResponse.
  const raw = isBlob(errObject?.raw)
    ? errObject?.raw
    : isBlob(errObject?.error)
      ? errObject.error
      : null;
  if (isBlob(raw)) {
    try {
      const body: unknown = JSON.parse(await raw.text());
      if (body !== null && typeof body === 'object') {
        const description = (body as { description?: unknown }).description;
        if (typeof description === 'string' && description.trim().length > 0) {
          return description;
        }
      }
    } catch {
      // El cuerpo no era JSON: se usa el mensaje normalizado.
    }
  }
  return getApiErrorMessage(err, fallback);
}
