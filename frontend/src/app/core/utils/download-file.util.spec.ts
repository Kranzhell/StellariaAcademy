import { describe, expect, it } from 'vitest';

import { blobErrorDescription } from './download-file.util';

function jsonBlob(body: unknown): Blob {
  return new Blob([JSON.stringify(body)], { type: 'application/json' });
}

describe('blobErrorDescription', () => {
  it('decodifica el JSON de error devuelto como Blob', async () => {
    const err = {
      status: 409,
      error: 'unknown_error',
      message: 'Http failure response',
      raw: jsonBlob({
        error: 'course_no_active_enrollments',
        description: 'The course has no active enrollments',
      }),
    };

    await expect(blobErrorDescription(err, 'fallback')).resolves.toBe(
      'The course has no active enrollments',
    );
  });

  it('usa el mensaje normalizado cuando el cuerpo no es un Blob útil', async () => {
    await expect(
      blobErrorDescription({ status: 403, error: 'forbidden', message: 'No permitido' }, 'fallback'),
    ).resolves.toBe('No permitido');
  });
});
