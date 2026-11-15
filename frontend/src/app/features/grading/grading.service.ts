import { HttpClient, HttpParams } from '@angular/common/http';
import { Service, inject } from '@angular/core';
import { Observable } from 'rxjs';

import {
  CalculateTermResultsRequest,
  CreateEvaluationRequest,
  EvaluationResponse,
  GradeRequest,
  GradeResponse,
  GradebookResponse,
  GradingPage,
  ListEvaluationsParams,
  ListGradesParams,
  ListTermResultsParams,
  MyScopeResponse,
  TermCalculationResponse,
  TermResultResponse,
  UpdateEvaluationRequest,
  VoidGradeBody,
} from './grading.types';

// =============================================================================
// GradingService — contrato Fase 6a
// =============================================================================
// Evaluaciones y notas se direccionan por `course_subject` (lectura/escritura
// de evaluaciones), por `evaluation` (notas) y por `course_subject` (resultados
// de lapso). El backend aplica `TeacherScope`: la guía solo lee y las
// respuestas de listado traen `via_homeroom_view`.
//
// `getGradebook`/`getMyScope` siguen apuntando a sus endpoints hasta que se
// implementen en la Fase 6b.
// =============================================================================

@Service()
export class GradingService {
  private readonly http = inject(HttpClient);

  // ── Evaluations ────────────────────────────────────────────────────────────

  listEvaluations(
    courseSubjectId: string,
    params?: ListEvaluationsParams,
  ): Observable<GradingPage<EvaluationResponse>> {
    return this.http.get<GradingPage<EvaluationResponse>>(
      `/course-subjects/${courseSubjectId}/evaluations`,
      { params: this.buildParams(params) },
    );
  }

  getEvaluation(id: string): Observable<EvaluationResponse> {
    return this.http.get<EvaluationResponse>(`/evaluations/${id}`);
  }

  createEvaluation(
    courseSubjectId: string,
    input: CreateEvaluationRequest,
  ): Observable<EvaluationResponse> {
    return this.http.post<EvaluationResponse>(
      `/course-subjects/${courseSubjectId}/evaluations`,
      input,
    );
  }

  updateEvaluation(id: string, input: UpdateEvaluationRequest): Observable<EvaluationResponse> {
    return this.http.patch<EvaluationResponse>(`/evaluations/${id}`, input);
  }

  deleteEvaluation(id: string): Observable<void> {
    return this.http.delete<void>(`/evaluations/${id}`);
  }

  // ── Grades ─────────────────────────────────────────────────────────────────

  listEvaluationGrades(
    evaluationId: string,
    params?: ListGradesParams,
  ): Observable<GradingPage<GradeResponse>> {
    return this.http.get<GradingPage<GradeResponse>>(
      `/evaluations/${evaluationId}/grades`,
      { params: this.buildParams(params) },
    );
  }

  listCourseSubjectGrades(
    courseSubjectId: string,
    params?: ListGradesParams,
  ): Observable<GradingPage<GradeResponse>> {
    return this.http.get<GradingPage<GradeResponse>>(
      `/course-subjects/${courseSubjectId}/grades`,
      { params: this.buildParams(params) },
    );
  }

  upsertGrade(
    evaluationId: string,
    enrollmentId: string,
    input: GradeRequest,
  ): Observable<GradeResponse> {
    return this.http.put<GradeResponse>(
      `/evaluations/${evaluationId}/grades/${enrollmentId}`,
      input,
    );
  }

  voidGrade(
    evaluationId: string,
    enrollmentId: string,
    body: VoidGradeBody,
  ): Observable<GradeResponse> {
    return this.http.post<GradeResponse>(
      `/evaluations/${evaluationId}/grades/${enrollmentId}/void`,
      body,
    );
  }

  // ── Term subject results ───────────────────────────────────────────────────

  listTermResults(
    courseSubjectId: string,
    params?: ListTermResultsParams,
  ): Observable<GradingPage<TermResultResponse>> {
    return this.http.get<GradingPage<TermResultResponse>>(
      `/course-subjects/${courseSubjectId}/term-results`,
      { params: this.buildParams(params) },
    );
  }

  calculateTermResults(
    courseSubjectId: string,
    termId: string,
    input: CalculateTermResultsRequest = {},
  ): Observable<TermCalculationResponse> {
    return this.http.post<TermCalculationResponse>(
      `/course-subjects/${courseSubjectId}/terms/${termId}/results/calculate`,
      input,
    );
  }

  // ── Gradebook + my-scope (pendiente 6b) ──────────────────────────────────

  getGradebook(courseSubjectId: string, termId: string): Observable<GradebookResponse> {
    return this.http.get<GradebookResponse>('/gradebook', {
      params: this.buildParams({
        course_subject_id: courseSubjectId,
        term_id: termId,
      }),
    });
  }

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
