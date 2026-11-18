import { HttpClient, HttpParams } from '@angular/common/http';
import { Service, inject } from '@angular/core';
import { Observable } from 'rxjs';

import { SchoolProfile, SchoolProfileUpdate } from './school-profile.types';

@Service()
export class SchoolProfileService {
  private readonly http = inject(HttpClient);

  get(): Observable<SchoolProfile> {
    return this.http.get<SchoolProfile>('/school-profile');
  }

  update(input: SchoolProfileUpdate): Observable<SchoolProfile> {
    return this.http.patch<SchoolProfile>('/school-profile', input);
  }

  uploadLogo(file: File): Observable<SchoolProfile> {
    const form = new FormData();
    form.append('file', file);
    return this.http.put<SchoolProfile>('/school-profile/logo', form);
  }

  removeLogo(): Observable<SchoolProfile> {
    return this.http.delete<SchoolProfile>('/school-profile/logo');
  }

  /** Descarga autenticada del logo: un `<img src>` no llevaría el JWT. */
  getLogo(version: string): Observable<Blob> {
    const params = new HttpParams().set('v', version);
    return this.http.get('/school-profile/logo', {
      params,
      responseType: 'blob',
    });
  }
}
