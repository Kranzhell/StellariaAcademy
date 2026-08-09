import { TestBed } from '@angular/core/testing';
import { HttpTestingController, provideHttpClientTesting } from '@angular/common/http/testing';
import { provideHttpClient, withInterceptors } from '@angular/common/http';

import { baseUrlInterceptor } from '@core/http/base-url.interceptor';
import { AcademicCalendarService } from './academic-calendar.service';
import { environment } from '@env/environment';
import {
  AcademicLevelResponse,
  AcademicTermResponse,
  CreateAcademicLevelRequest,
  CreateAcademicTermRequest,
  CreateSchoolYearRequest,
  Page,
  SchoolYearResponse,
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

  // ── Fixtures alineadas con el contrato VE (ADR-0007) ─────────────────────

  const schoolYearFixture: SchoolYearResponse = {
    id: '00000000-0000-0000-0000-000000000001',
    code: 'SY2025',
    name: '2025-2026',
    start_date: '2025-09-01',
    end_date: '2026-07-31',
    is_current: true,
    is_archived: false,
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
    is_default: true,
  };

  const academicLevelFixture: AcademicLevelResponse = {
    id: '00000000-0000-0000-0000-000000000020',
    level_number: 1,
    name: 'Preescolar I',
    stage: 'preschool',
    default_grading_scale: 'qualitative_letters_a_e',
    stage_order: 1,
    is_active: true,
  };

  // ── School years ─────────────────────────────────────────────────────────

  describe('schoolYears', () => {
    it('listSchoolYears issues GET /school-years', () => {
      service.listSchoolYears().subscribe();
      const req = http.expectOne(`${environment.apiBaseUrl}/school-years`);
      expect(req.request.method).toBe('GET');
      req.flush({ items: [], next_cursor: null });
    });

    it('listSchoolYears forwards cursor and limit as query params', () => {
      service.listSchoolYears({ cursor: 'abc', limit: 5 }).subscribe();
      const req = http.expectOne(
        (r) => r.url === `${environment.apiBaseUrl}/school-years`,
      );
      expect(req.request.params.get('cursor')).toBe('abc');
      expect(req.request.params.get('limit')).toBe('5');
      req.flush({ items: [], next_cursor: null });
    });

    it('listSchoolYears omits empty optional params', () => {
      service.listSchoolYears({}).subscribe();
      const req = http.expectOne(
        (r) => r.url === `${environment.apiBaseUrl}/school-years`,
      );
      expect(req.request.params.keys().length).toBe(0);
      req.flush({ items: [], next_cursor: null });
    });

    it('listSchoolYears returns Page<SchoolYearResponse>', () => {
      const page: Page<SchoolYearResponse> = {
        items: [schoolYearFixture],
        next_cursor: null,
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

    it('createSchoolYear issues POST /school-years with the year_start contract', () => {
      const req: CreateSchoolYearRequest = {
        year_start: 2026,
        override_is_current: false,
      };
      service.createSchoolYear(req).subscribe();
      const httpReq = http.expectOne(`${environment.apiBaseUrl}/school-years`);
      expect(httpReq.request.method).toBe('POST');
      expect(httpReq.request.body).toEqual(req);
      httpReq.flush(schoolYearFixture);
    });

    it('updateSchoolYear issues PATCH /school-years/{id}', () => {
      const body: UpdateSchoolYearRequest = {
        start_date: '2026-10-01',
        end_date: '2027-06-30',
      };
      service.updateSchoolYear(schoolYearFixture.id, body).subscribe();
      const req = http.expectOne(
        `${environment.apiBaseUrl}/school-years/${schoolYearFixture.id}`,
      );
      expect(req.request.method).toBe('PATCH');
      expect(req.request.body).toEqual(body);
      req.flush(schoolYearFixture);
    });
  });

  // ── Academic terms ───────────────────────────────────────────────────────

  describe('terms', () => {
    it('listTerms issues GET /school-years/{id}/terms', () => {
      service.listTerms(schoolYearFixture.id).subscribe();
      const req = http.expectOne(
        `${environment.apiBaseUrl}/school-years/${schoolYearFixture.id}/terms`,
      );
      expect(req.request.method).toBe('GET');
      req.flush({ items: [], next_cursor: null });
    });

    it('listTerms forwards cursor and limit as query params', () => {
      service
        .listTerms(schoolYearFixture.id, { cursor: 'xyz', limit: 10 })
        .subscribe();
      const req = http.expectOne(
        (r) =>
          r.url ===
          `${environment.apiBaseUrl}/school-years/${schoolYearFixture.id}/terms`,
      );
      expect(req.request.params.get('cursor')).toBe('xyz');
      expect(req.request.params.get('limit')).toBe('10');
      req.flush({ items: [], next_cursor: null });
    });

    it('listTerms returns Page<AcademicTermResponse>', () => {
      const page: Page<AcademicTermResponse> = {
        items: [termFixture],
        next_cursor: null,
      };
      let actual: Page<AcademicTermResponse> | undefined;
      service.listTerms(schoolYearFixture.id).subscribe((p) => (actual = p));
      http
        .expectOne(
          `${environment.apiBaseUrl}/school-years/${schoolYearFixture.id}/terms`,
        )
        .flush(page);
      expect(actual).toEqual(page);
    });

    it('createTerm issues POST /school-years/{id}/terms with the VE contract', () => {
      const req: CreateAcademicTermRequest = {
        term_number: 2,
        start_date: '2026-01-05',
        end_date: '2026-04-17',
      };
      service.createTerm(schoolYearFixture.id, req).subscribe();
      const httpReq = http.expectOne(
        `${environment.apiBaseUrl}/school-years/${schoolYearFixture.id}/terms`,
      );
      expect(httpReq.request.method).toBe('POST');
      expect(httpReq.request.body).toEqual(req);
      httpReq.flush(termFixture);
    });

    it('updateTerm issues PATCH /school-years/{id}/terms/{termId}', () => {
      const body: UpdateAcademicTermRequest = {
        start_date: '2026-09-15',
        end_date: '2026-12-20',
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
    it('listAcademicLevels issues GET /academic-levels', () => {
      service.listAcademicLevels().subscribe();
      const req = http.expectOne(
        `${environment.apiBaseUrl}/academic-levels`,
      );
      expect(req.request.method).toBe('GET');
      req.flush({ items: [], next_cursor: null });
    });

    it('listAcademicLevels forwards cursor and limit as query params', () => {
      service.listAcademicLevels({ cursor: 'def', limit: 5 }).subscribe();
      const req = http.expectOne(
        (r) => r.url === `${environment.apiBaseUrl}/academic-levels`,
      );
      expect(req.request.params.get('cursor')).toBe('def');
      expect(req.request.params.get('limit')).toBe('5');
      req.flush({ items: [], next_cursor: null });
    });

    it('listAcademicLevels returns Page<AcademicLevelResponse>', () => {
      const page: Page<AcademicLevelResponse> = {
        items: [academicLevelFixture],
        next_cursor: null,
      };
      let actual: Page<AcademicLevelResponse> | undefined;
      service.listAcademicLevels().subscribe((p) => (actual = p));
      http.expectOne(`${environment.apiBaseUrl}/academic-levels`).flush(page);
      expect(actual).toEqual(page);
    });

    it('getAcademicLevel issues GET /academic-levels/{id}', () => {
      service.getAcademicLevel(academicLevelFixture.id).subscribe();
      const req = http.expectOne(
        `${environment.apiBaseUrl}/academic-levels/${academicLevelFixture.id}`,
      );
      expect(req.request.method).toBe('GET');
      req.flush(academicLevelFixture);
    });

    it('createAcademicLevel issues POST /academic-levels with the VE contract', () => {
      const req: CreateAcademicLevelRequest = {
        level_number: 2,
        name: 'Preescolar II',
        stage: 'preschool',
        default_grading_scale: 'qualitative_letters_a_e',
      };
      service.createAcademicLevel(req).subscribe();
      const httpReq = http.expectOne(
        `${environment.apiBaseUrl}/academic-levels`,
      );
      expect(httpReq.request.method).toBe('POST');
      expect(httpReq.request.body).toEqual(req);
      httpReq.flush(academicLevelFixture);
    });
  });
});
