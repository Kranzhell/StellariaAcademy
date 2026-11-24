import { HttpClient, HttpParams, HttpResponse } from '@angular/common/http';
import { Service, inject } from '@angular/core';
import { Observable } from 'rxjs';

import {
  AnnualCalculationResponse,
  AnnualResultResponse,
  AuditSummaryResponse,
  CalculateTermResultsRequest,
  CreateEvaluationRequest,
  EvaluationResponse,
  GradeRequest,
  GradeResponse,
  GradebookResponse,
  GradingPage,
  ListAnnualResultsParams,
  ListEvaluationsParams,
  ListGradesParams,
  ListTermResultsParams,
  MyScopeResponse,
  RemediationRequest,
  ReportCardResponse,
  TermCalculationResponse,
  TermResultResponse,
  UpdateEvaluationRequest,
  VoidGradeBody,
} from './grading.types';

// =============================================================================
// GradingService — contrato Fase 6b
// =============================================================================
// Evaluaciones y notas se direccionan por `course_subject` (lectura/escritura
// de evaluaciones), por `evaluation` (notas) y por `course_subject` (resultados
// de lapso y anuales). El backend aplica `TeacherScope`: la guía solo lee y las
// respuestas de listado traen `via_homeroom_view`. El boletín se consulta por
// matrícula; el gradebook y el alcance exponen `can_write` por materia.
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

  getGrade(id: string): Observable<GradeResponse> {
    return this.http.get<GradeResponse>(`/grades/${id}`);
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

  getTermResult(id: string): Observable<TermResultResponse> {
    return this.http.get<TermResultResponse>(`/term-results/${id}`);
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

  // ── Annual subject results + remediation ───────────────────────────────────

  calculateAnnualResults(courseSubjectId: string): Observable<AnnualCalculationResponse> {
    return this.http.post<AnnualCalculationResponse>(
      `/course-subjects/${courseSubjectId}/annual-result/calculate`,
      {},
    );
  }

  listAnnualResults(
    courseSubjectId: string,
    params?: ListAnnualResultsParams,
  ): Observable<GradingPage<AnnualResultResponse>> {
    return this.http.get<GradingPage<AnnualResultResponse>>(
      `/course-subjects/${courseSubjectId}/annual-results`,
      { params: this.buildParams(params) },
    );
  }

  getAnnualResult(id: string): Observable<AnnualResultResponse> {
    return this.http.get<AnnualResultResponse>(`/annual-results/${id}`);
  }

  applyRemediation(id: string, input: RemediationRequest): Observable<AnnualResultResponse> {
    return this.http.post<AnnualResultResponse>(`/annual-results/${id}/remediation`, input);
  }

  // ── Report card, gradebook y alcance ───────────────────────────────────────

  getReportCard(enrollmentId: string): Observable<ReportCardResponse> {
    return this.http.get<ReportCardResponse>(
      `/enrollments/${enrollmentId}/report-card`,
    );
  }

  downloadReportCardPdf(enrollmentId: string, termId: string): Observable<HttpResponse<Blob>> {
    return this.http.get(`/enrollments/${enrollmentId}/report-card/pdf`, {
      params: this.buildParams({ term_id: termId }),
      responseType: 'blob',
      observe: 'response',
    });
  }

  downloadCourseReportCardsPdf(courseId: string, termId: string): Observable<HttpResponse<Blob>> {
    return this.http.get(`/courses/${courseId}/report-cards/pdf`, {
      params: this.buildParams({ term_id: termId }),
      responseType: 'blob',
      observe: 'response',
    });
  }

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

  /** Resumen agregado para auditoría (solo roles de oficina; el docente recibe 403). */
  getAuditSummary(schoolYearId: string, termId: string): Observable<AuditSummaryResponse> {
    return this.http.get<AuditSummaryResponse>('/grading/audit-summary', {
      params: this.buildParams({
        school_year_id: schoolYearId,
        term_id: termId,
      }),
    });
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
