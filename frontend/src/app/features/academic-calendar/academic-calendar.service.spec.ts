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

  // ── Fixtures ────────────────────────────────────────────────────────────

  const schoolYearFixture: SchoolYearResponse = {
    id: '00000000-0000-0000-0000-000000000001',
    code: '2025-2026',
    name: 'Año Escolar 2025–2026',
    start_date: '2025-09-01',
    end_date: '2026-06-30',
    is_current: true,
    is_archived: false,
  };

  const termFixture: AcademicTermResponse = {
    id: '00000000-0000-0000-0000-000000000010',
    school_year_id: schoolYearFixture.id,
    term_number: 1,
    name: 'Primer Lapse',
    start_date: '2025-09-01',
    end_date: '2025-12-15',
    is_open: true,
    force_open: false,
  };

  const academicLevelFixture: AcademicLevelResponse = {
    id: '00000000-0000-0000-0000-000000000020',
    level_number: 1,
    name: 'Primero',
    stage: 'primary',
    default_grading_scale: 'numeric_1_5',
  };

  // ── School years ────────────────────────────────────────────────────────

  describe('schoolYears', () => {
    it('listSchoolYears should GET /academic-calendar/school-years', () => {
      service.listSchoolYears().subscribe();

      const req = http.expectOne(`${environment.apiBaseUrl}/academic-calendar/school-years`);
      expect(req.request.method).toBe('GET');
      req.flush({ items: [], next_cursor: null });
    });

    it('listSchoolYears should forward cursor and limit as query params when provided', () => {
      service.listSchoolYears({ cursor: 'abc', limit: 5 }).subscribe();

      const req = http.expectOne((r) => r.url === `${environment.apiBaseUrl}/academic-calendar/school-years`);
      expect(req.request.params.get('cursor')).toBe('abc');
      expect(req.request.params.get('limit')).toBe('5');
      req.flush({ items: [], next_cursor: null });
    });

    it('listSchoolYears should return Page<SchoolYearResponse>', () => {
      const page: Page<SchoolYearResponse> = { items: [schoolYearFixture], next_cursor: null };
      let actual: Page<SchoolYearResponse> | undefined;

      service.listSchoolYears().subscribe((p) => (actual = p));

      http.expectOne(`${environment.apiBaseUrl}/academic-calendar/school-years`).flush(page);
      expect(actual).toEqual(page);
    });

    it('getSchoolYear should GET /academic-calendar/school-years/{id}', () => {
      service.getSchoolYear(schoolYearFixture.id).subscribe();

      const req = http.expectOne(`${environment.apiBaseUrl}/academic-calendar/school-years/${schoolYearFixture.id}`);
      expect(req.request.method).toBe('GET');
      req.flush(schoolYearFixture);
    });

    it('omits empty optional query params', () => {
      service.listSchoolYears({}).subscribe();

      const req = http.expectOne((r) => r.url === `${environment.apiBaseUrl}/academic-calendar/school-years`);
      expect(req.request.params.keys().length).toBe(0);
      req.flush({ items: [], next_cursor: null });
    });

    it('createSchoolYear should POST /academic-calendar/school-years with body', () => {
      const req: CreateSchoolYearRequest = {
        code: '2026-2027',
        name: 'Año 2026–2027',
        start_date: '2026-09-01',
        end_date: '2027-06-30',
        is_current: false,
      };

      service.createSchoolYear(req).subscribe();

      const httpReq = http.expectOne(`${environment.apiBaseUrl}/academic-calendar/school-years`);
      expect(httpReq.request.method).toBe('POST');
      expect(httpReq.request.body).toEqual(req);
      httpReq.flush(schoolYearFixture);
    });
  });

  // ── Academic terms ─────────────────────────────────────────────────────

  describe('terms', () => {
    it('listTerms should GET /academic-calendar/school-years/{id}/terms', () => {
      service.listTerms(schoolYearFixture.id).subscribe();

      const req = http.expectOne(
        `${environment.apiBaseUrl}/academic-calendar/school-years/${schoolYearFixture.id}/terms`,
      );
      expect(req.request.method).toBe('GET');
      req.flush({ items: [], next_cursor: null });
    });

    it('listTerms should forward cursor and limit as query params', () => {
      service.listTerms(schoolYearFixture.id, { cursor: 'xyz', limit: 10 }).subscribe();

      const req = http.expectOne(
        (r) => r.url === `${environment.apiBaseUrl}/academic-calendar/school-years/${schoolYearFixture.id}/terms`,
      );
      expect(req.request.params.get('cursor')).toBe('xyz');
      expect(req.request.params.get('limit')).toBe('10');
      req.flush({ items: [], next_cursor: null });
    });

    it('listTerms should return Page<AcademicTermResponse>', () => {
      const page: Page<AcademicTermResponse> = { items: [termFixture], next_cursor: null };
      let actual: Page<AcademicTermResponse> | undefined;

      service.listTerms(schoolYearFixture.id).subscribe((p) => (actual = p));

      http
        .expectOne(`${environment.apiBaseUrl}/academic-calendar/school-years/${schoolYearFixture.id}/terms`)
        .flush(page);
      expect(actual).toEqual(page);
    });

    it('getTerm should GET /academic-calendar/terms/{id}', () => {
      service.getTerm(termFixture.id).subscribe();

      const req = http.expectOne(`${environment.apiBaseUrl}/academic-calendar/terms/${termFixture.id}`);
      expect(req.request.method).toBe('GET');
      req.flush(termFixture);
    });

    it('omits empty optional query params for terms', () => {
      service.listTerms(schoolYearFixture.id, {}).subscribe();

      const req = http.expectOne(
        (r) => r.url === `${environment.apiBaseUrl}/academic-calendar/school-years/${schoolYearFixture.id}/terms`,
      );
      expect(req.request.params.keys().length).toBe(0);
      req.flush({ items: [], next_cursor: null });
    });

    it('createTerm should POST /academic-calendar/school-years/{id}/terms with body', () => {
      const req: CreateAcademicTermRequest = {
        term_number: 2,
        name: 'Segundo Lapse',
        start_date: '2026-01-15',
        end_date: '2026-04-30',
        is_open: false,
      };

      service.createTerm(schoolYearFixture.id, req).subscribe();

      const httpReq = http.expectOne(
        `${environment.apiBaseUrl}/academic-calendar/school-years/${schoolYearFixture.id}/terms`,
      );
      expect(httpReq.request.method).toBe('POST');
      expect(httpReq.request.body).toEqual(req);
      httpReq.flush(termFixture);
    });
  });

  // ── Academic levels ────────────────────────────────────────────────────

  describe('academicLevels', () => {
    it('listAcademicLevels should GET /academic-calendar/academic-levels', () => {
      service.listAcademicLevels().subscribe();

      const req = http.expectOne(`${environment.apiBaseUrl}/academic-calendar/academic-levels`);
      expect(req.request.method).toBe('GET');
      req.flush({ items: [], next_cursor: null });
    });

    it('listAcademicLevels should forward cursor and limit as query params when provided', () => {
      service.listAcademicLevels({ cursor: 'def', limit: 5 }).subscribe();

      const req = http.expectOne((r) => r.url === `${environment.apiBaseUrl}/academic-calendar/academic-levels`);
      expect(req.request.params.get('cursor')).toBe('def');
      expect(req.request.params.get('limit')).toBe('5');
      req.flush({ items: [], next_cursor: null });
    });

    it('listAcademicLevels should return Page<AcademicLevelResponse>', () => {
      const page: Page<AcademicLevelResponse> = { items: [academicLevelFixture], next_cursor: null };
      let actual: Page<AcademicLevelResponse> | undefined;

      service.listAcademicLevels().subscribe((p) => (actual = p));

      http.expectOne(`${environment.apiBaseUrl}/academic-calendar/academic-levels`).flush(page);
      expect(actual).toEqual(page);
    });

    it('getAcademicLevel should GET /academic-calendar/academic-levels/{id}', () => {
      service.getAcademicLevel(academicLevelFixture.id).subscribe();

      const req = http.expectOne(
        `${environment.apiBaseUrl}/academic-calendar/academic-levels/${academicLevelFixture.id}`,
      );
      expect(req.request.method).toBe('GET');
      req.flush(academicLevelFixture);
    });

    it('omits empty optional query params for academicLevels', () => {
      service.listAcademicLevels({}).subscribe();

      const req = http.expectOne((r) => r.url === `${environment.apiBaseUrl}/academic-calendar/academic-levels`);
      expect(req.request.params.keys().length).toBe(0);
      req.flush({ items: [], next_cursor: null });
    });

    it('createAcademicLevel should POST /academic-calendar/academic-levels with body', () => {
      const req: CreateAcademicLevelRequest = {
        level_number: 2,
        name: 'Segundo',
        stage: 'primary',
        default_grading_scale: 'numeric_1_5',
      };

      service.createAcademicLevel(req).subscribe();

      const httpReq = http.expectOne(`${environment.apiBaseUrl}/academic-calendar/academic-levels`);
      expect(httpReq.request.method).toBe('POST');
      expect(httpReq.request.body).toEqual(req);
      httpReq.flush(academicLevelFixture);
    });
  });
});
