import { TestBed } from '@angular/core/testing';
import { HttpTestingController, provideHttpClientTesting } from '@angular/common/http/testing';
import { provideHttpClient, withInterceptors } from '@angular/common/http';
import { describe, expect, it, beforeEach, afterEach, inject } from 'vitest';

import { baseUrlInterceptor } from '@core/http/base-url.interceptor';
import { GradingService } from './grading.service';
import { environment } from '@env/environment';

describe('GradingService', () => {
  let service: GradingService;
  let http: HttpTestingController;

  beforeEach(() => {
    TestBed.configureTestingModule({
      providers: [
        provideHttpClient(withInterceptors([baseUrlInterceptor])),
        provideHttpClientTesting(),
      ],
    });
    service = TestBed.inject(GradingService);
    http = TestBed.inject(HttpTestingController);
  });

  afterEach(() => {
    http.verify();
  });

  it('listEvaluations hace GET /course-subjects/{id}/evaluations', () => {
    service.listEvaluations('cs-1', { term_id: 't-1', page: 2, page_size: 20 }).subscribe();
    const req = http.expectOne(
      (r) => r.url === `${environment.apiBaseUrl}/course-subjects/cs-1/evaluations`,
    );
    expect(req.request.method).toBe('GET');
    expect(req.request.params.get('term_id')).toBe('t-1');
    expect(req.request.params.get('page')).toBe('2');
    expect(req.request.params.get('page_size')).toBe('20');
    req.flush({});
  });

  it('createEvaluation hace POST con el course_subject en la ruta', () => {
    service
      .createEvaluation('cs-1', { term_id: 't-1', title: 'Examen', weight_percentage: 40 })
      .subscribe();
    const req = http.expectOne(
      (r) => r.url === `${environment.apiBaseUrl}/course-subjects/cs-1/evaluations`,
    );
    expect(req.request.method).toBe('POST');
    expect(req.request.body.title).toBe('Examen');
    expect(req.request.body.weight_percentage).toBe(40);
    req.flush({});
  });

  it('upsertGrade hace PUT /evaluations/{id}/grades/{enrollment}', () => {
    service
      .upsertGrade('eval-1', 'enr-1', { quantitative_grade: 15.25 })
      .subscribe();
    const req = http.expectOne(
      (r) => r.url === `${environment.apiBaseUrl}/evaluations/eval-1/grades/enr-1`,
    );
    expect(req.request.method).toBe('PUT');
    expect(req.request.body.quantitative_grade).toBe(15.25);
    req.flush({});
  });

  it('voidGrade hace POST al endpoint de anulación con el motivo', () => {
    service.voidGrade('eval-1', 'enr-1', { void_reason: 'Inasistencia' }).subscribe();
    const req = http.expectOne(
      (r) => r.url === `${environment.apiBaseUrl}/evaluations/eval-1/grades/enr-1/void`,
    );
    expect(req.request.method).toBe('POST');
    expect(req.request.body.void_reason).toBe('Inasistencia');
    req.flush({});
  });

  it('downloadReportCardPdf pide el PDF individual como Blob', () => {
    service.downloadReportCardPdf('enr-1', 'term-3').subscribe();
    const req = http.expectOne(
      (r) => r.url === `${environment.apiBaseUrl}/enrollments/enr-1/report-card/pdf`,
    );
    expect(req.request.method).toBe('GET');
    expect(req.request.responseType).toBe('blob');
    expect(req.request.params.get('term_id')).toBe('term-3');
    req.flush(new Blob(['%PDF-1.7'], { type: 'application/pdf' }));
  });

  it('downloadCourseReportCardsPdf pide el lote de la sección como Blob', () => {
    service.downloadCourseReportCardsPdf('course-1', 'term-2').subscribe();
    const req = http.expectOne(
      (r) => r.url === `${environment.apiBaseUrl}/courses/course-1/report-cards/pdf`,
    );
    expect(req.request.method).toBe('GET');
    expect(req.request.responseType).toBe('blob');
    expect(req.request.params.get('term_id')).toBe('term-2');
    req.flush(new Blob(['%PDF-1.7'], { type: 'application/pdf' }));
  });

  it('calculateTermResults hace POST al cierre de lapso', () => {
    service.calculateTermResults('cs-1', 'term-1').subscribe();
    const req = http.expectOne(
      (r) =>
        r.url ===
        `${environment.apiBaseUrl}/course-subjects/cs-1/terms/term-1/results/calculate`,
    );
    expect(req.request.method).toBe('POST');
    req.flush({ calculated: 0, skipped: 0 });
  });

  it('calculateAnnualResults hace POST al cierre anual', () => {
    service.calculateAnnualResults('cs-1').subscribe();
    const req = http.expectOne(
      (r) => r.url === `${environment.apiBaseUrl}/course-subjects/cs-1/annual-result/calculate`,
    );
    expect(req.request.method).toBe('POST');
    req.flush({ calculated: 1, skipped: 0 });
  });

  it('listAnnualResults hace GET /course-subjects/{id}/annual-results', () => {
    service.listAnnualResults('cs-1', { page: 2, page_size: 20 }).subscribe();
    const req = http.expectOne(
      (r) => r.url === `${environment.apiBaseUrl}/course-subjects/cs-1/annual-results`,
    );
    expect(req.request.method).toBe('GET');
    expect(req.request.params.get('page')).toBe('2');
    expect(req.request.params.get('page_size')).toBe('20');
    req.flush({});
  });

  it('applyRemediation hace POST /annual-results/{id}/remediation', () => {
    service
      .applyRemediation('annual-1', { remediation_grade: 12.5, remediation_notes: 'Extra' })
      .subscribe();
    const req = http.expectOne(
      (r) => r.url === `${environment.apiBaseUrl}/annual-results/annual-1/remediation`,
    );
    expect(req.request.method).toBe('POST');
    expect(req.request.body.remediation_grade).toBe(12.5);
    req.flush({});
  });

  it('getReportCard hace GET /enrollments/{id}/report-card', () => {
    service.getReportCard('enr-1').subscribe();
    const req = http.expectOne(
      (r) => r.url === `${environment.apiBaseUrl}/enrollments/enr-1/report-card`,
    );
    expect(req.request.method).toBe('GET');
    req.flush({});
  });

  it('getGradebook hace GET /gradebook con course_subject_id y term_id', () => {
    service.getGradebook('cs-1', 't-1').subscribe();
    const req = http.expectOne((r) => r.url === `${environment.apiBaseUrl}/gradebook`);
    expect(req.request.method).toBe('GET');
    expect(req.request.params.get('course_subject_id')).toBe('cs-1');
    expect(req.request.params.get('term_id')).toBe('t-1');
    req.flush({});
  });

  it('getMyScope hace GET /my-scope sin params', () => {
    service.getMyScope().subscribe();
    const req = http.expectOne((r) => r.url === `${environment.apiBaseUrl}/my-scope`);
    expect(req.request.method).toBe('GET');
    expect(req.request.params.keys().length).toBe(0);
    req.flush({ stages: [], course_subjects: [] });
  });
});
