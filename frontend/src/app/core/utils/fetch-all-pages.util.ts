import { EMPTY, Observable, defer, expand, reduce, take } from 'rxjs';

export interface PagedResult<T> {
  readonly items: readonly T[];
  readonly page: number;
  readonly total_pages: number;
}

export function fetchAllPages<T>(
  fetch: (page: number) => Observable<PagedResult<T>>,
  maxPages = 20,
): Observable<T[]> {
  const cap = Number.isFinite(maxPages) && maxPages > 0 ? Math.floor(maxPages) : 20;

  return defer(() => {
    let warned = false;
    return fetch(1).pipe(
      expand((result) => {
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
