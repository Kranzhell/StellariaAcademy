import { HttpClient, HttpParams } from '@angular/common/http';
import { Service, inject } from '@angular/core';
import { Observable } from 'rxjs';

import {
  AcademicLevelResponse,
  AcademicTermResponse,
  CreateAcademicLevelRequest,
  CreateAcademicTermRequest,
  CreateSchoolYearRequest,
  ListAcademicLevelsParams,
  ListAcademicTermsParams,
  ListSchoolYearsParams,
  Page,
  SchoolYearResponse,
} from './academic-calendar.types';

// =============================================================================
// AcademicCalendarService
// =============================================================================
// Cliente HTTP del feature academic-calendar. Cubre 11 endpoints del backend:
// 3 listados paginados con cursor, 3 detalles, 3 creates.
// Read-only MVP — edit/delete queda para iteraciones futuras.
// =============================================================================

@Service()
export class AcademicCalendarService {
  private readonly http = inject(HttpClient);

  private buildParams(params?: object): HttpParams {
    let httpParams = new HttpParams();
    if (!params) {
      return httpParams;
    }
    for (const [key, value] of Object.entries(params)) {
      if (value === undefined || value === null || value === '') {
        continue;
      }
      httpParams = httpParams.set(key, String(value));
    }
    return httpParams;
  }

  // ── School years ────────────────────────────────────────────────────────

  listSchoolYears(params?: ListSchoolYearsParams): Observable<Page<SchoolYearResponse>> {
    return this.http.get<Page<SchoolYearResponse>>('/academic-calendar/school-years', {
      params: this.buildParams(params),
    });
  }

  getSchoolYear(id: string): Observable<SchoolYearResponse> {
    return this.http.get<SchoolYearResponse>(`/academic-calendar/school-years/${id}`);
  }

  createSchoolYear(body: CreateSchoolYearRequest): Observable<SchoolYearResponse> {
    return this.http.post<SchoolYearResponse>('/academic-calendar/school-years', body);
  }

  // ── Academic terms (nested under school-year) ───────────────────────────

  listTerms(schoolYearId: string, params?: ListAcademicTermsParams): Observable<Page<AcademicTermResponse>> {
    return this.http.get<Page<AcademicTermResponse>>(
      `/academic-calendar/school-years/${schoolYearId}/terms`,
      { params: this.buildParams(params) },
    );
  }

  getTerm(id: string): Observable<AcademicTermResponse> {
    return this.http.get<AcademicTermResponse>(`/academic-calendar/terms/${id}`);
  }

  createTerm(schoolYearId: string, body: CreateAcademicTermRequest): Observable<AcademicTermResponse> {
    return this.http.post<AcademicTermResponse>(
      `/academic-calendar/school-years/${schoolYearId}/terms`,
      body,
    );
  }

  // ── Academic levels ─────────────────────────────────────────────────────

  listAcademicLevels(params?: ListAcademicLevelsParams): Observable<Page<AcademicLevelResponse>> {
    return this.http.get<Page<AcademicLevelResponse>>('/academic-calendar/academic-levels', {
      params: this.buildParams(params),
    });
  }

  getAcademicLevel(id: string): Observable<AcademicLevelResponse> {
    return this.http.get<AcademicLevelResponse>(`/academic-calendar/academic-levels/${id}`);
  }

  createAcademicLevel(body: CreateAcademicLevelRequest): Observable<AcademicLevelResponse> {
    return this.http.post<AcademicLevelResponse>('/academic-calendar/academic-levels', body);
  }
}
