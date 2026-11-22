import { TestBed } from '@angular/core/testing';
import { HttpTestingController, provideHttpClientTesting } from '@angular/common/http/testing';
import { provideHttpClient, withInterceptors } from '@angular/common/http';

import { baseUrlInterceptor } from '@core/http/base-url.interceptor';
import { AcademicCalendarService } from './academic-calendar.service';
import { environment } from '@env/environment';
import {
  AcademicLevelResponse,
  AcademicTermResponse,
  CreateSchoolYearRequest,
  Page,
  SchoolYearResponse,
  TermCloseImpactResponse,
  UpdateAcademicTermRequest,
  UpdateSchoolYearRequest,
} from './academic-calendar.types';

describe('AcademicCalendarService', () => {
  let service: AcademicCalendarService;
  let http: HttpTestingController;

  beforeEach(() => {
    TestBed.configureTestingModule({
      providers: [
        provideHttpClient(withInterceptors([baseUrlInterceptor])),
        provideHttpClientTesting(),
      ],
    });
    service = TestBed.inject(AcademicCalendarService);
    http = TestBed.inject(HttpTestingController);
  });

  afterEach(() => http.verify());

  // ── Fixtures alineadas con el contrato del backend Loco ─────────────────

  const schoolYearFixture: SchoolYearResponse = {
    id: '00000000-0000-0000-0000-000000000001',
    code: '2025-2026',
    name: 'Año Escolar 2025-2026',
    start_date: '2025-09-01',
    end_date: '2026-07-31',
    status: 'planned',
    term_count: 3,
    open_terms: 1,
  };

  const termFixture: AcademicTermResponse = {
    id: '00000000-0000-0000-0000-000000000010',
    school_year_id: schoolYearFixture.id,
    term_number: 1,
    name: 'Primer Lapso',
    start_date: '2025-09-01',
    end_date: '2025-12-15',
    is_open: true,
    force_open: false,
  };

  const academicLevelFixture: AcademicLevelResponse = {
    id: '00000000-0000-0000-0000-000000000020',
    level_number: 1,
    name: 'Preescolar I',
    stage: 'preschool',
    grading_regime: 'descriptive',
    stage_order: 1,
    is_active: true,
  };

  // ── School years ─────────────────────────────────────────────────────────

  describe('schoolYears', () => {
    it('listSchoolYears issues GET /school-years', () => {
      service.listSchoolYears().subscribe();
      const req = http.expectOne(`${environment.apiBaseUrl}/school-years`);
      expect(req.request.method).toBe('GET');
      req.flush({
        items: [],
        page: 1,
        page_size: 25,
        total_pages: 0,
        total_items: 0,
      });
    });

    it('listSchoolYears forwards page and page_size as query params', () => {
      service.listSchoolYears({ page: 2, page_size: 5 }).subscribe();
      const req = http.expectOne(
        (r) => r.url === `${environment.apiBaseUrl}/school-years`,
      );
      expect(req.request.params.get('page')).toBe('2');
      expect(req.request.params.get('page_size')).toBe('5');
      req.flush({
        items: [],
        page: 2,
        page_size: 5,
        total_pages: 0,
        total_items: 0,
      });
    });

    it('listSchoolYears returns Page<SchoolYearResponse>', () => {
      const page: Page<SchoolYearResponse> = {
        items: [schoolYearFixture],
        page: 1,
        page_size: 12,
        total_pages: 1,
        total_items: 1,
      };
      let actual: Page<SchoolYearResponse> | undefined;
      service.listSchoolYears().subscribe((p) => (actual = p));
      http.expectOne(`${environment.apiBaseUrl}/school-years`).flush(page);
      expect(actual).toEqual(page);
    });

    it('getSchoolYear issues GET /school-years/{id}', () => {
      service.getSchoolYear(schoolYearFixture.id).subscribe();
      const req = http.expectOne(
        `${environment.apiBaseUrl}/school-years/${schoolYearFixture.id}`,
      );
      expect(req.request.method).toBe('GET');
      req.flush(schoolYearFixture);
    });

    it('createSchoolYear issues POST /school-years with year_start', () => {
      const req: CreateSchoolYearRequest = {
        year_start: 2026,
        start_date: '2026-09-01',
        end_date: '2027-07-31',
      };
      service.createSchoolYear(req).subscribe();
      const httpReq = http.expectOne(`${environment.apiBaseUrl}/school-years`);
      expect(httpReq.request.method).toBe('POST');
      expect(httpReq.request.body).toEqual(req);
      httpReq.flush(schoolYearFixture);
    });

    it('updateSchoolYear issues PATCH /school-years/{id}', () => {
      const body: UpdateSchoolYearRequest = {
        status: 'active',
      };
      service.updateSchoolYear(schoolYearFixture.id, body).subscribe();
      const req = http.expectOne(
        `${environment.apiBaseUrl}/school-years/${schoolYearFixture.id}`,
      );
      expect(req.request.method).toBe('PATCH');
      expect(req.request.body).toEqual(body);
      req.flush({ ...schoolYearFixture, status: 'active' });
    });
  });

  // ── Academic terms ───────────────────────────────────────────────────────

  describe('terms', () => {
    it('listTerms issues GET /school-years/{id}/terms and returns an array', () => {
      let actual: AcademicTermResponse[] | undefined;
      service.listTerms(schoolYearFixture.id).subscribe((terms) => (actual = terms));
      const req = http.expectOne(
        `${environment.apiBaseUrl}/school-years/${schoolYearFixture.id}/terms`,
      );
      expect(req.request.method).toBe('GET');
      const terms = [termFixture];
      req.flush(terms);
      expect(actual).toEqual(terms);
    });

    it('getTerm issues GET /school-years/{id}/terms/{termId}', () => {
      service.getTerm(schoolYearFixture.id, termFixture.id).subscribe();
      const req = http.expectOne(
        `${environment.apiBaseUrl}/school-years/${schoolYearFixture.id}/terms/${termFixture.id}`,
      );
      expect(req.request.method).toBe('GET');
      req.flush(termFixture);
    });

    it('getTermCloseImpact issues GET .../terms/{termId}/close-impact', () => {
      let actual: TermCloseImpactResponse | undefined;
      service
        .getTermCloseImpact(schoolYearFixture.id, termFixture.id)
        .subscribe((impact) => (actual = impact));
      const req = http.expectOne(
        `${environment.apiBaseUrl}/school-years/${schoolYearFixture.id}/terms/${termFixture.id}/close-impact`,
      );
      expect(req.request.method).toBe('GET');
      const impact: TermCloseImpactResponse = {
        draft_evaluations: 2,
        primary_subjects_to_consolidate: 14,
        enrollments_without_result: 3,
      };
      req.flush(impact);
      expect(actual).toEqual(impact);
    });

    it('updateTerm issues PATCH /school-years/{id}/terms/{termId}', () => {
      const body: UpdateAcademicTermRequest = {
        start_date: '2026-09-15',
        end_date: '2026-12-20',
        is_open: true,
      };
      service
        .updateTerm(schoolYearFixture.id, termFixture.id, body)
        .subscribe();
      const req = http.expectOne(
        `${environment.apiBaseUrl}/school-years/${schoolYearFixture.id}/terms/${termFixture.id}`,
      );
      expect(req.request.method).toBe('PATCH');
      expect(req.request.body).toEqual(body);
      req.flush(termFixture);
    });
  });

  // ── Academic levels ─────────────────────────────────────────────────────

  describe('academicLevels', () => {
    it('listAcademicLevels issues GET /academic-levels and returns an array', () => {
      let actual: AcademicLevelResponse[] | undefined;
      service.listAcademicLevels().subscribe((levels) => (actual = levels));
      const req = http.expectOne(`${environment.apiBaseUrl}/academic-levels`);
      expect(req.request.method).toBe('GET');
      const levels = [academicLevelFixture];
      req.flush(levels);
      expect(actual).toEqual(levels);
    });

    it('getAcademicLevel issues GET /academic-levels/{id}', () => {
      service.getAcademicLevel(academicLevelFixture.id).subscribe();
      const req = http.expectOne(
        `${environment.apiBaseUrl}/academic-levels/${academicLevelFixture.id}`,
      );
      expect(req.request.method).toBe('GET');
      req.flush(academicLevelFixture);
    });

    it('updateAcademicLevel issues PATCH /academic-levels/{id} with is_active', () => {
      service
        .updateAcademicLevel(academicLevelFixture.id, { is_active: false })
        .subscribe();
      const req = http.expectOne(
        `${environment.apiBaseUrl}/academic-levels/${academicLevelFixture.id}`,
      );
      expect(req.request.method).toBe('PATCH');
      expect(req.request.body).toEqual({ is_active: false });
      req.flush({ ...academicLevelFixture, is_active: false });
    });
  });
});
