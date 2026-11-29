import { describe, expect, it, vi } from 'vitest';
import { of } from 'rxjs';
import { lastValueFrom } from 'rxjs';

import { fetchAllPages, PagedResult } from './fetch-all-pages.util';

function page<T>(items: T[], number: number, total: number): PagedResult<T> {
  return { items, page: number, total_pages: total };
}

describe('fetchAllPages', () => {
  it('concatena todas las páginas en orden', async () => {
    const fetch = vi.fn((p: number) => of(page([`a${p}`, `b${p}`], p, 3)));

    const result = await lastValueFrom(fetchAllPages(fetch));

    expect(result).toEqual(['a1', 'b1', 'a2', 'b2', 'a3', 'b3']);
    expect(fetch.mock.calls.map((c) => c[0])).toEqual([1, 2, 3]);
  });

  it('se detiene con una página vacía aunque diga que hay más páginas', async () => {
    const fetch = vi
      .fn()
      .mockReturnValueOnce(of(page(['a'], 1, 5)))
      .mockReturnValueOnce(of(page([], 2, 5)));

    const result = await lastValueFrom(fetchAllPages(fetch));

    expect(result).toEqual(['a']);
    expect(fetch).toHaveBeenCalledTimes(2);
  });

  it('respeta maxPages y una página con page no finito no entra en bucle', async () => {
    const fetch = vi.fn((p: number) => of(page([p], p, 100)));

    const result = await lastValueFrom(fetchAllPages(fetch, 3));

    expect(result).toEqual([1, 2, 3]);
    expect(fetch).toHaveBeenCalledTimes(3);

    const anomalous = await lastValueFrom(
      fetchAllPages(() => of(page(['x'], Number.NaN, 10)), 2),
    );
    expect(anomalous).toEqual(['x']);
  });

  it('avisa por consola cuando llega al tope con páginas pendientes', async () => {
    const warn = vi.spyOn(console, 'warn').mockImplementation(() => undefined);
    const fetch = vi.fn((p: number) => of(page([p], p, 5)));

    const result = await lastValueFrom(fetchAllPages(fetch, 2));

    expect(result).toEqual([1, 2]);
    expect(fetch).toHaveBeenCalledTimes(2);
    expect(warn).toHaveBeenCalledOnce();
    expect(warn.mock.calls[0][0]).toContain('3 páginas quedan sin descargar');
    warn.mockRestore();
  });
});
