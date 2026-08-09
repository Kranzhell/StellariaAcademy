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
  UpdateAcademicTermRequest,
  UpdateSchoolYearRequest,
} from './academic-calendar.types';

// =============================================================================
// AcademicCalendarService
// =============================================================================
// Cliente HTTP del feature academic-calendar. Cubre los endpoints del backend:
//   * Años escolares: list, get, create, update.
//   * Lapsos: list, create, update (nested bajo el año escolar).
//   * Niveles académicos: list, get, create (solo admin).
//
// Contrato alineado con el sistema educativo venezolano — ver ADR-0007.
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

  listSchoolYears(
    params?: ListSchoolYearsParams,
  ): Observable<Page<SchoolYearResponse>> {
    return this.http.get<Page<SchoolYearResponse>>('/school-years', {
      params: this.buildParams(params),
    });
  }

  getSchoolYear(id: string): Observable<SchoolYearResponse> {
    return this.http.get<SchoolYearResponse>(`/school-years/${id}`);
  }

  createSchoolYear(
    body: CreateSchoolYearRequest,
  ): Observable<SchoolYearResponse> {
    return this.http.post<SchoolYearResponse>('/school-years', body);
  }

  updateSchoolYear(
    id: string,
    body: UpdateSchoolYearRequest,
  ): Observable<SchoolYearResponse> {
    return this.http.patch<SchoolYearResponse>(
      `/school-years/${id}`,
      body,
    );
  }

  // ── Academic terms (nested under school-year) ───────────────────────────

  listTerms(
    schoolYearId: string,
    params?: ListAcademicTermsParams,
  ): Observable<Page<AcademicTermResponse>> {
    return this.http.get<Page<AcademicTermResponse>>(
      `/school-years/${schoolYearId}/terms`,
      { params: this.buildParams(params) },
    );
  }

  createTerm(
    schoolYearId: string,
    body: CreateAcademicTermRequest,
  ): Observable<AcademicTermResponse> {
    return this.http.post<AcademicTermResponse>(
      `/school-years/${schoolYearId}/terms`,
      body,
    );
  }

  updateTerm(
    schoolYearId: string,
    termId: string,
    body: UpdateAcademicTermRequest,
  ): Observable<AcademicTermResponse> {
    return this.http.patch<AcademicTermResponse>(
      `/school-years/${schoolYearId}/terms/${termId}`,
      body,
    );
  }

  // ── Academic levels ─────────────────────────────────────────────────────

  listAcademicLevels(
    params?: ListAcademicLevelsParams,
  ): Observable<Page<AcademicLevelResponse>> {
    return this.http.get<Page<AcademicLevelResponse>>('/academic-levels', {
      params: this.buildParams(params),
    });
  }

  getAcademicLevel(id: string): Observable<AcademicLevelResponse> {
    return this.http.get<AcademicLevelResponse>(`/academic-levels/${id}`);
  }

  createAcademicLevel(
    body: CreateAcademicLevelRequest,
  ): Observable<AcademicLevelResponse> {
    return this.http.post<AcademicLevelResponse>('/academic-levels', body);
  }
}
