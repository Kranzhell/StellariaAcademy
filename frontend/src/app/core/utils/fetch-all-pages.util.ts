import { EMPTY, Observable, defer, expand, reduce, take } from 'rxjs';

/** Contrato mínimo de una respuesta paginada de Loco (`PageResponse`). */
export interface PagedResult<T> {
  readonly items: readonly T[];
  readonly page: number;
  readonly total_pages: number;
}

/**
 * Recorre todas las páginas de un endpoint paginado y devuelve un único array.
 *
 * Alternativa limpia al `page_size: 100` silencioso: el llamador no necesita
 * conocer el tamaño de página del backend y no se trunca ningún catálogo.
 * Se detiene ante respuestas anómalas (página vacía, `page` no finito,
 * `total_pages` agotado) y tiene un tope defensivo configurable (`maxPages`).
 * Si se alcanza el tope quedando páginas por descargar, avisa por consola:
 * nunca se trunca en silencio.
 */
export function fetchAllPages<T>(
  fetch: (page: number) => Observable<PagedResult<T>>,
  maxPages = 20,
): Observable<T[]> {
  const cap = Number.isFinite(maxPages) && maxPages > 0 ? Math.floor(maxPages) : 20;

  return defer(() => {
    let warned = false;
    return fetch(1).pipe(
      expand((result) => {
        // Una página con `page` inválido es una respuesta anómala: cortar de inmediato
        // para no repetir la misma petición hasta agotar el tope.
        if (!Number.isFinite(result.page) || result.page <= 0) {
          return EMPTY;
        }
        const next = result.page + 1;
        if (!result.items?.length || result.page >= result.total_pages) {
          return EMPTY;
        }
        if (next > cap) {
          if (!warned) {
            warned = true;
            console.warn(
              `fetchAllPages: tope de ${cap} páginas alcanzado; ` +
                `${result.total_pages - result.page} páginas quedan sin descargar.`,
            );
          }
          return EMPTY;
        }
        return fetch(next);
      }),
      take(cap),
      reduce((all: T[], result) => all.concat([...result.items]), [] as T[]),
    );
  });
}
