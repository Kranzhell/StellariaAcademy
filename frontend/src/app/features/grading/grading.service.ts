import { HttpClient, HttpParams } from '@angular/common/http';
import { Service, inject } from '@angular/core';
import { Observable } from 'rxjs';

import {
  CreateEvaluationRequest,
  CreateGradeRequest,
  CreateTermResultRequest,
  EvaluationResponse,
  GradeResponse,
  ListEvaluationsParams,
  ListGradesParams,
  ListTermResultsParams,
  Page,
  SupersedeGradeRequest,
  TermResultResponse,
  VoidGradeBody,
} from './grading.types';

// =============================================================================
// GradingService
// =============================================================================
// Cliente HTTP del feature grading. Cubre los 12 endpoints del backend
// (filtrados por el TeacherScope del solicitante cuando el rol es Teacher):
// 3 listados paginados, 3 gets, 3 creates, 1 supersede, 1 void, 1 delete-eval.
// NO guarda estado: la paginación la gestiona cada componente.
// =============================================================================

@Service()
export class GradingService {
  private readonly http = inject(HttpClient);

  // ── Evaluations ────────────────────────────────────────────────────────────

  listEvaluations(params?: ListEvaluationsParams): Observable<Page<EvaluationResponse>> {
    return this.http.get<Page<EvaluationResponse>>('/evaluations', {
      params: this.buildParams(params),
    });
  }

  getEvaluation(id: string): Observable<EvaluationResponse> {
    return this.http.get<EvaluationResponse>(`/evaluations/${id}`);
  }

  createEvaluation(input: CreateEvaluationRequest): Observable<EvaluationResponse> {
    return this.http.post<EvaluationResponse>('/evaluations', input);
  }

  deleteEvaluation(id: string): Observable<void> {
    return this.http.delete<void>(`/evaluations/${id}`);
  }

  // ── Grades ─────────────────────────────────────────────────────────────────

  listGrades(params?: ListGradesParams): Observable<Page<GradeResponse>> {
    return this.http.get<Page<GradeResponse>>('/grades', {
      params: this.buildParams(params),
    });
  }

  getGrade(id: string): Observable<GradeResponse> {
    return this.http.get<GradeResponse>(`/grades/${id}`);
  }

  createGrade(input: CreateGradeRequest): Observable<GradeResponse> {
    return this.http.post<GradeResponse>('/grades', input);
  }

  supersedeGrade(id: string, input: SupersedeGradeRequest): Observable<GradeResponse> {
    return this.http.patch<GradeResponse>(`/grades/${id}`, input);
  }

  voidGrade(id: string, body: VoidGradeBody): Observable<void> {
    return this.http.delete<void>(`/grades/${id}`, { body });
  }

  // ── Term subject results ───────────────────────────────────────────────────

  listTermResults(params?: ListTermResultsParams): Observable<Page<TermResultResponse>> {
    return this.http.get<Page<TermResultResponse>>('/term-results', {
      params: this.buildParams(params),
    });
  }

  getTermResult(id: string): Observable<TermResultResponse> {
    return this.http.get<TermResultResponse>(`/term-results/${id}`);
  }

  createTermResult(input: CreateTermResultRequest): Observable<TermResultResponse> {
    return this.http.post<TermResultResponse>('/term-results', input);
  }

  // ── Helpers ────────────────────────────────────────────────────────────────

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
}
