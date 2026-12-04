import { HttpClient, HttpParams } from '@angular/common/http';
import { Service, inject } from '@angular/core';
import { Observable } from 'rxjs';

import {
  AnnualConsolidationResponse,
  AcademicLevelResponse,
  AcademicTermResponse,
  CloneStructureOptions,
  CloneStructurePreviewResponse,
  CloneStructureResponse,
  CreateSchoolYearRequest,
  ListSchoolYearsParams,
  Page,
  PromoteYearOptions,
  PromoteYearPreviewResponse,
  PromoteYearResponse,
  SchoolYearResponse,
  TermCloseImpactResponse,
  UpdateAcademicLevelRequest,
  UpdateAcademicTermRequest,
  UpdateSchoolYearRequest,
  YearCloseImpactResponse,
} from '@core/models/academic-calendar.types';


@Service()
export class AcademicCalendarService {
  private readonly http = inject(HttpClient);

  private buildParams(params?: ListSchoolYearsParams): HttpParams {
    let httpParams = new HttpParams();
    if (!params) {
      return httpParams;
    }
    for (const [key, value] of Object.entries(params)) {
      if (value === undefined || value === null) {
        continue;
      }
      httpParams = httpParams.set(key, String(value));
    }
    return httpParams;
  }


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
    return this.http.patch<SchoolYearResponse>(`/school-years/${id}`, body);
  }

  getYearCloseImpact(id: string): Observable<YearCloseImpactResponse> {
    return this.http.get<YearCloseImpactResponse>(
      `/school-years/${id}/close-impact`,
    );
  }

  consolidateAnnualResults(id: string): Observable<AnnualConsolidationResponse> {
    return this.http.post<AnnualConsolidationResponse>(
      `/school-years/${id}/annual-results/calculate`,
      {},
    );
  }

  getCloneStructurePreview(
    id: string,
    params: CloneStructureOptions,
  ): Observable<CloneStructurePreviewResponse> {
    return this.http.get<CloneStructurePreviewResponse>(
      `/school-years/${id}/clone-structure/preview`,
      {
        params: new HttpParams({
          fromObject: {
            source_school_year_id: params.source_school_year_id,
            copy_homeroom_team: String(params.copy_homeroom_team ?? false),
            copy_specialists: String(params.copy_specialists ?? false),
            copy_capacity: String(params.copy_capacity ?? true),
          },
        }),
      },
    );
  }

  getPromoteYearPreview(
    id: string,
    params: { source_school_year_id: string },
  ): Observable<PromoteYearPreviewResponse> {
    return this.http.get<PromoteYearPreviewResponse>(
      `/school-years/${id}/promote-year/preview`,
      {
        params: new HttpParams({
          fromObject: { source_school_year_id: params.source_school_year_id },
        }),
      },
    );
  }

  promoteYear(
    id: string,
    body: PromoteYearOptions,
  ): Observable<PromoteYearResponse> {
    return this.http.post<PromoteYearResponse>(
      `/school-years/${id}/promote-year`,
      body,
    );
  }

  cloneStructure(
    id: string,
    body: CloneStructureOptions,
  ): Observable<CloneStructureResponse> {
    return this.http.post<CloneStructureResponse>(
      `/school-years/${id}/clone-structure`,
      body,
    );
  }


  listTerms(schoolYearId: string): Observable<AcademicTermResponse[]> {
    return this.http.get<AcademicTermResponse[]>(
      `/school-years/${schoolYearId}/terms`,
    );
  }

  getTerm(
    schoolYearId: string,
    termId: string,
  ): Observable<AcademicTermResponse> {
    return this.http.get<AcademicTermResponse>(
      `/school-years/${schoolYearId}/terms/${termId}`,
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

  getTermCloseImpact(
    schoolYearId: string,
    termId: string,
  ): Observable<TermCloseImpactResponse> {
    return this.http.get<TermCloseImpactResponse>(
      `/school-years/${schoolYearId}/terms/${termId}/close-impact`,
    );
  }


  listAcademicLevels(): Observable<AcademicLevelResponse[]> {
    return this.http.get<AcademicLevelResponse[]>('/academic-levels');
  }

  getAcademicLevel(id: string): Observable<AcademicLevelResponse> {
    return this.http.get<AcademicLevelResponse>(`/academic-levels/${id}`);
  }

  updateAcademicLevel(
    id: string,
    body: UpdateAcademicLevelRequest,
  ): Observable<AcademicLevelResponse> {
    return this.http.patch<AcademicLevelResponse>(
      `/academic-levels/${id}`,
      body,
    );
  }
}
