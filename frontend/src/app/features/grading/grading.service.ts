import { HttpClient, HttpParams } from '@angular/common/http';
import { Service, inject } from '@angular/core';
import { Observable } from 'rxjs';

import {
  CreateEvaluationRequest,
  CreateGradeRequest,
  CreateTermResultRequest,
  EvaluationResponse,
  GradeResponse,
  GradebookResponse,
  ListEvaluationsParams,
  ListGradesParams,
  ListTermResultsParams,
  MyScopeResponse,
  Page,
  SupersedeGradeRequest,
  TermResultResponse,
  VoidGradeBody,
} from './grading.types';

// =============================================================================
// GradingService
// =============================================================================
// Cliente HTTP del feature grading. Cubre los 14 endpoints del backend
// (filtrados por el TeacherScope del solicitante cuando el rol es Teacher):
// 3 listados paginados, 3 gets, 3 creates, 1 supersede, 1 void, 1 delete-eval,
// 1 gradebook (matriz agregada), 1 my-scope (resumen del alcance del docente).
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

  // ── Gradebook + my-scope (Iter 22) ────────────────────────────────────────

  /// Devuelve la matriz agregada del gradebook para
  /// `(course_subject_id, term_id)`. Filtra por `TeacherScope` cuando
  /// el solicitante es docente: 404 si la materia está fuera del alcance.
  getGradebook(courseSubjectId: string, termId: string): Observable<GradebookResponse> {
    return this.http.get<GradebookResponse>('/gradebook', {
      params: this.buildParams({
        course_subject_id: courseSubjectId,
        term_id: termId,
      }),
    });
  }

  /// Resumen del alcance del solicitante (etapas + course_subjects con
  /// sus lapsos). El docente lo consume para alimentar el picker del
  /// gradebook y el banner stage-aware del home.
  getMyScope(): Observable<MyScopeResponse> {
    return this.http.get<MyScopeResponse>('/my-scope');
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
