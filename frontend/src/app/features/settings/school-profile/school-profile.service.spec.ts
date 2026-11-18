import { provideHttpClient, withInterceptors } from '@angular/common/http';
import { HttpTestingController, provideHttpClientTesting } from '@angular/common/http/testing';
import { TestBed } from '@angular/core/testing';
import { beforeEach, describe, expect, it } from 'vitest';

import { baseUrlInterceptor } from '@core/http/base-url.interceptor';
import { environment } from '@env/environment';

import { SchoolProfileService } from './school-profile.service';

describe('SchoolProfileService', () => {
  let service: SchoolProfileService;
  let http: HttpTestingController;

  beforeEach(() => {
    TestBed.configureTestingModule({
      providers: [
        provideHttpClient(withInterceptors([baseUrlInterceptor])),
        provideHttpClientTesting(),
      ],
    });
    service = TestBed.inject(SchoolProfileService);
    http = TestBed.inject(HttpTestingController);
  });

  it('consulta y actualiza el perfil', () => {
    service.get().subscribe();
    const get = http.expectOne(`${environment.apiBaseUrl}/school-profile`);
    expect(get.request.method).toBe('GET');
    get.flush({});

    service.update({ school_name: 'Demo' }).subscribe();
    const patch = http.expectOne(`${environment.apiBaseUrl}/school-profile`);
    expect(patch.request.method).toBe('PATCH');
    expect(patch.request.body.school_name).toBe('Demo');
    patch.flush({});
  });

  it('sube y quita el logo', () => {
    const file = new File([new Uint8Array([1, 2, 3])], 'logo.png', { type: 'image/png' });
    service.uploadLogo(file).subscribe();
    const put = http.expectOne(`${environment.apiBaseUrl}/school-profile/logo`);
    expect(put.request.method).toBe('PUT');
    expect((put.request.body as FormData).get('file')).toBeTruthy();
    put.flush({});

    service.removeLogo().subscribe();
    const del = http.expectOne(`${environment.apiBaseUrl}/school-profile/logo`);
    expect(del.request.method).toBe('DELETE');
    del.flush({});
  });

  it('descarga el logo como Blob con el parámetro de versión', () => {
    service.getLogo('2026-11-18T00:00:00Z').subscribe();
    const request = http.expectOne(
      (req) => req.url === `${environment.apiBaseUrl}/school-profile/logo`,
    );
    expect(request.request.method).toBe('GET');
    expect(request.request.responseType).toBe('blob');
    expect(request.request.params.get('v')).toBe('2026-11-18T00:00:00Z');
    request.flush(new Blob(['PNG']));
  });
});
