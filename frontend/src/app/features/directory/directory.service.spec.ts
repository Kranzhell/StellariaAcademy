import { HttpParams } from '@angular/common/http';
import { TestBed } from '@angular/core/testing';
import { HttpTestingController, provideHttpClientTesting } from '@angular/common/http/testing';
import { provideHttpClient, withInterceptors } from '@angular/common/http';

import { baseUrlInterceptor } from '@core/http/base-url.interceptor';
import { DirectoryService } from './directory.service';
import { environment } from '@env/environment';
import {
  CreateEmployeeRequest,
  CreateGuardianRequest,
  CreateStudentRequest,
  EmployeeResponse,
  GuardianResponse,
  LinkGuardianRequest,
  Page,
  PersonResponse,
  StudentGuardianResponse,
  StudentResponse,
  UpdateEmployeeRequest,
  UpdateGuardianRequest,
  UpdatePersonRequest,
  UpdateStudentRequest,
} from './directory.types';

describe('DirectoryService', () => {
  let service: DirectoryService;
  let http: HttpTestingController;

  beforeEach(() => {
    TestBed.configureTestingModule({
      providers: [
        provideHttpClient(withInterceptors([baseUrlInterceptor])),
        provideHttpClientTesting(),
      ],
    });
    service = TestBed.inject(DirectoryService);
    http = TestBed.inject(HttpTestingController);
  });

  afterEach(() => http.verify());

  function pageOf<T>(items: T[], page = 1, totalPages = 1): Page<T> {
    return {
      items,
      page,
      page_size: 25,
      total_pages: totalPages,
      total_items: items.length,
    };
  }

  const personFixture: PersonResponse = {
    id: '00000000-0000-0000-0000-000000000001',
    first_names: 'Ada',
    last_names: 'Lovelace',
    document_type: 'V',
    document_number: '12345678',
    birth_date: '1815-12-10',
    gender: 'female',
    address: null,
    phone: null,
    email: null,
  };

  describe('people', () => {
    it('listPeople should GET /people and return the page', () => {
      const page = pageOf([personFixture]);

      let actual: Page<PersonResponse> | undefined;
      service.listPeople().subscribe((p) => (actual = p));

      const req = http.expectOne(`${environment.apiBaseUrl}/people`);
      expect(req.request.method).toBe('GET');
      expect(req.request.params.has('page')).toBe(false);
      expect(req.request.params.has('page_size')).toBe(false);
      req.flush(page);

      expect(actual).toEqual(page);
    });

    it('listPeople should forward page and page_size as query params when provided', () => {
      service.listPeople({ page: 2, page_size: 10 }).subscribe();

      const req = http.expectOne((r) => r.url === `${environment.apiBaseUrl}/people`);
      expect(req.request.params.get('page')).toBe('2');
      expect(req.request.params.get('page_size')).toBe('10');
      req.flush(pageOf([], 2));
    });

    it('getPerson should GET /people/{id}', () => {
      service.getPerson('11111111-1111-1111-1111-111111111111').subscribe();

      const req = http.expectOne(
        `${environment.apiBaseUrl}/people/11111111-1111-1111-1111-111111111111`,
      );
      expect(req.request.method).toBe('GET');
      req.flush(personFixture);
    });

    it('createPerson should POST /people', () => {
      const input = { first_names: 'Ada', last_names: 'Lovelace' };

      service.createPerson(input).subscribe();

      const req = http.expectOne(`${environment.apiBaseUrl}/people`);
      expect(req.request.method).toBe('POST');
      expect(req.request.body).toEqual(input);
      req.flush(personFixture);
    });

    it('softDeletePerson should DELETE /people/{id}', () => {
      service.softDeletePerson('11111111-1111-1111-1111-111111111111').subscribe();

      const req = http.expectOne(
        `${environment.apiBaseUrl}/people/11111111-1111-1111-1111-111111111111`,
      );
      expect(req.request.method).toBe('DELETE');
      req.flush(null);
    });

    it('updatePerson should PATCH /people/{id} and return the updated person', () => {
      const body: UpdatePersonRequest = { phone: '+58-412-1234567', address: 'Av. Bolivar' };
      const updated: PersonResponse = { ...personFixture, phone: '+58-412-1234567', address: 'Av. Bolivar' };

      let actual: PersonResponse | undefined;
      service.updatePerson(personFixture.id, body).subscribe((p) => (actual = p));

      const req = http.expectOne(`${environment.apiBaseUrl}/people/${personFixture.id}`);
      expect(req.request.method).toBe('PATCH');
      expect(req.request.body).toEqual(body);
      req.flush(updated);

      expect(actual).toEqual(updated);
    });

    it('updatePerson should send an empty `email: ""` to clear the address book entry', () => {
      service.updatePerson(personFixture.id, { email: '' }).subscribe();

      const req = http.expectOne(`${environment.apiBaseUrl}/people/${personFixture.id}`);
      expect(req.request.method).toBe('PATCH');
      expect(req.request.body).toEqual({ email: '' });
      req.flush(personFixture);
    });
  });

  describe('employees', () => {
    const employeeFixture: EmployeeResponse = {
      id: '00000000-0000-0000-0000-000000000010',
      person_id: personFixture.id,
      employee_code: 'EMP-001',
      employee_type: 'teacher',
      position: 'Docente',
      specialty: null,
      hired_on: '2026-01-15',
      ended_on: null,
      person: personFixture,
    };

    it('listEmployees should GET /employees', () => {
      service.listEmployees().subscribe();

      const req = http.expectOne(`${environment.apiBaseUrl}/employees`);
      expect(req.request.method).toBe('GET');
      req.flush(pageOf([]));
    });

    it('listEmployees should forward employee_type filter', () => {
      service.listEmployees({ employee_type: 'teacher' }).subscribe();

      const req = http.expectOne((r) => r.url === `${environment.apiBaseUrl}/employees`);
      expect(req.request.params.get('employee_type')).toBe('teacher');
      req.flush(pageOf([]));
    });

    it('getEmployee should GET /employees/{id}', () => {
      service.getEmployee('22222222-2222-2222-2222-222222222222').subscribe();

      const req = http.expectOne(
        `${environment.apiBaseUrl}/employees/22222222-2222-2222-2222-222222222222`,
      );
      expect(req.request.method).toBe('GET');
      req.flush(employeeFixture);
    });

    it('createEmployee should POST /employees', () => {
      const req: CreateEmployeeRequest = {
        person: { first_names: 'Ada', last_names: 'Lovelace' },
        employee_type: 'teacher',
      };

      service.createEmployee(req).subscribe();

      const httpReq = http.expectOne(`${environment.apiBaseUrl}/employees`);
      expect(httpReq.request.method).toBe('POST');
      expect(httpReq.request.body).toEqual(req);
      req && httpReq.flush(employeeFixture);
    });

    it('softDeleteEmployee should DELETE /employees/{id}', () => {
      service.softDeleteEmployee('22222222-2222-2222-2222-222222222222').subscribe();

      const req = http.expectOne(
        `${environment.apiBaseUrl}/employees/22222222-2222-2222-2222-222222222222`,
      );
      expect(req.request.method).toBe('DELETE');
      req.flush(null);
    });

    it('updateEmployee should PATCH /employees/{id} and return the updated employee', () => {
      const body: UpdateEmployeeRequest = { position: 'Docente titular', specialty: 'Matemáticas' };
      const updated: EmployeeResponse = { ...employeeFixture, position: 'Docente titular', specialty: 'Matemáticas' };

      let actual: EmployeeResponse | undefined;
      service.updateEmployee(employeeFixture.id, body).subscribe((e) => (actual = e));

      const req = http.expectOne(`${environment.apiBaseUrl}/employees/${employeeFixture.id}`);
      expect(req.request.method).toBe('PATCH');
      expect(req.request.body).toEqual(body);
      req.flush(updated);

      expect(actual).toEqual(updated);
    });
  });

  describe('students', () => {
    const studentFixture: StudentResponse = {
      id: '00000000-0000-0000-0000-000000000020',
      person_id: personFixture.id,
      student_code: 'EST-001',
      admission_date: '2026-01-15',
      exit_date: null,
      person: personFixture,
    };

    it('listStudents should GET /students', () => {
      service.listStudents().subscribe();

      const req = http.expectOne(`${environment.apiBaseUrl}/students`);
      expect(req.request.method).toBe('GET');
      req.flush(pageOf([]));
    });

    it('getStudent should GET /students/{id}', () => {
      service.getStudent('33333333-3333-3333-3333-333333333333').subscribe();

      const req = http.expectOne(
        `${environment.apiBaseUrl}/students/33333333-3333-3333-3333-333333333333`,
      );
      expect(req.request.method).toBe('GET');
      req.flush(studentFixture);
    });

    it('createStudent should POST /students', () => {
      const req: CreateStudentRequest = {
        person: { first_names: 'Ada', last_names: 'Lovelace' },
      };

      service.createStudent(req).subscribe();

      const httpReq = http.expectOne(`${environment.apiBaseUrl}/students`);
      expect(httpReq.request.method).toBe('POST');
      expect(httpReq.request.body).toEqual(req);
      httpReq.flush(studentFixture);
    });

    it('softDeleteStudent should DELETE /students/{id}', () => {
      service.softDeleteStudent('33333333-3333-3333-3333-333333333333').subscribe();

      const req = http.expectOne(
        `${environment.apiBaseUrl}/students/33333333-3333-3333-3333-333333333333`,
      );
      expect(req.request.method).toBe('DELETE');
      req.flush(null);
    });

    it('updateStudent should PATCH /students/{id} and return the updated student', () => {
      const body: UpdateStudentRequest = { admission_date: '2026-09-01' };
      const updated: StudentResponse = {
        ...studentFixture,
        admission_date: '2026-09-01',
      };

      let actual: StudentResponse | undefined;
      service.updateStudent(studentFixture.id, body).subscribe((s) => (actual = s));

      const req = http.expectOne(`${environment.apiBaseUrl}/students/${studentFixture.id}`);
      expect(req.request.method).toBe('PATCH');
      expect(req.request.body).toEqual(body);
      req.flush(updated);

      expect(actual).toEqual(updated);
    });

    it('listStudentGuardians should GET /students/{id}/guardians', () => {
      service.listStudentGuardians('33333333-3333-3333-3333-333333333333').subscribe();

      const req = http.expectOne(
        `${environment.apiBaseUrl}/students/33333333-3333-3333-3333-333333333333/guardians`,
      );
      expect(req.request.method).toBe('GET');
      req.flush(pageOf([]));
    });

    it('linkGuardian should POST /students/{id}/guardians', () => {
      const linkReq: LinkGuardianRequest = {
        guardian_id: '44444444-4444-4444-4444-444444444444',
        relationship: 'mother',
        is_primary: true,
      };

      service.linkGuardian('33333333-3333-3333-3333-333333333333', linkReq).subscribe();

      const req = http.expectOne(
        `${environment.apiBaseUrl}/students/33333333-3333-3333-3333-333333333333/guardians`,
      );
      expect(req.request.method).toBe('POST');
      expect(req.request.body).toEqual(linkReq);
      const response: StudentGuardianResponse = {
        id: '00000000-0000-0000-0000-000000000050',
        student_id: '33333333-3333-3333-3333-333333333333',
        guardian_id: '44444444-4444-4444-4444-444444444444',
        relationship: 'mother',
        is_primary: true,
        can_pick_up: false,
        receives_notifications: true,
      };
      req.flush(response);
    });

    it('unlinkGuardian should DELETE /students/{student_id}/guardians/{guardian_id}', () => {
      service
        .unlinkGuardian(
          '33333333-3333-3333-3333-333333333333',
          '44444444-4444-4444-4444-444444444444',
        )
        .subscribe();

      const req = http.expectOne(
        `${environment.apiBaseUrl}/students/33333333-3333-3333-3333-333333333333/guardians/44444444-4444-4444-4444-444444444444`,
      );
      expect(req.request.method).toBe('DELETE');
      req.flush(null);
    });
  });

  describe('guardians', () => {
    const guardianFixture: GuardianResponse = {
      id: '00000000-0000-0000-0000-000000000040',
      person_id: personFixture.id,
      occupation: 'Madre',
      person: personFixture,
    };

    it('listGuardians should GET /guardians', () => {
      service.listGuardians().subscribe();

      const req = http.expectOne(`${environment.apiBaseUrl}/guardians`);
      expect(req.request.method).toBe('GET');
      req.flush(pageOf([]));
    });

    it('getGuardian should GET /guardians/{id}', () => {
      service.getGuardian('55555555-5555-5555-5555-555555555555').subscribe();

      const req = http.expectOne(
        `${environment.apiBaseUrl}/guardians/55555555-5555-5555-5555-555555555555`,
      );
      expect(req.request.method).toBe('GET');
      req.flush(guardianFixture);
    });

    it('createGuardian should POST /guardians', () => {
      const req: CreateGuardianRequest = {
        person: { first_names: 'Ana', last_names: 'Lovelace' },
        occupation: 'Madre',
      };

      service.createGuardian(req).subscribe();

      const httpReq = http.expectOne(`${environment.apiBaseUrl}/guardians`);
      expect(httpReq.request.method).toBe('POST');
      expect(httpReq.request.body).toEqual(req);
      httpReq.flush(guardianFixture);
    });

    it('softDeleteGuardian should DELETE /guardians/{id}', () => {
      service.softDeleteGuardian('55555555-5555-5555-5555-555555555555').subscribe();

      const req = http.expectOne(
        `${environment.apiBaseUrl}/guardians/55555555-5555-5555-5555-555555555555`,
      );
      expect(req.request.method).toBe('DELETE');
      req.flush(null);
    });

    it('updateGuardian should PATCH /guardians/{id} and return the updated guardian', () => {
      const body: UpdateGuardianRequest = { occupation: 'Docente jubilada' };
      const updated: GuardianResponse = { ...guardianFixture, occupation: 'Docente jubilada' };

      let actual: GuardianResponse | undefined;
      service.updateGuardian(guardianFixture.id, body).subscribe((g) => (actual = g));

      const req = http.expectOne(`${environment.apiBaseUrl}/guardians/${guardianFixture.id}`);
      expect(req.request.method).toBe('PATCH');
      expect(req.request.body).toEqual(body);
      req.flush(updated);

      expect(actual).toEqual(updated);
    });
  });

  describe('Bloque 3 — búsqueda y altas atómicas', () => {
    it('searchPeople hace GET /people/search con documento normalizado', () => {
      service.searchPeople({ document_type: 'V', document_number: '14820310' }).subscribe();
      const req = http.expectOne(
        (r) =>
          r.url === `${environment.apiBaseUrl}/people/search` &&
          r.params.get('document_number') === '14820310',
      );
      expect(req.request.method).toBe('GET');
      req.flush({ items: [] });
    });

    it('listStudents reenvía q y enrollment_status al servidor', () => {
      service
        .listStudents({ q: 'María', enrollment_status: 'enrolled', page: 1, page_size: 25 })
        .subscribe();
      const req = http.expectOne(
        (r) =>
          r.url === `${environment.apiBaseUrl}/students` &&
          r.params.get('q') === 'María' &&
          r.params.get('enrollment_status') === 'enrolled',
      );
      req.flush({ items: [], page: 1, page_size: 25, total_pages: 1, total_items: 0 });
    });

    it('createStudentFull hace POST /students/full con el bloque guardians', () => {
      const body = {
        student: { person: { first_names: 'Ana', last_names: 'Pérez' } },
        guardians: [
          {
            guardian_id: 'gua-1',
            relationship: 'mother' as const,
            is_primary: true,
            can_pick_up: true,
            receives_notifications: true,
          },
        ],
        enrollment: { course_id: 'course-1' },
      };
      service.createStudentFull(body).subscribe();
      const req = http.expectOne(`${environment.apiBaseUrl}/students/full`);
      expect(req.request.method).toBe('POST');
      expect(req.request.body.guardians).toHaveLength(1);
      req.flush({ student: {}, guardians: [], enrollment: null });
    });

    it('createEmployeeFull hace POST /employees/full con la cuenta opcional', () => {
      const body = {
        employee: { employee_type: 'teacher' as const, person: { first_names: 'Luisa', last_names: 'Gómez' } },
        account: { username: 'luisa.gomez', email: 'luisa@escuela.local', password: 'password123' },
      };
      service.createEmployeeFull(body).subscribe();
      const req = http.expectOne(`${environment.apiBaseUrl}/employees/full`);
      expect(req.request.method).toBe('POST');
      expect(req.request.body).toEqual(body);
      req.flush({ employee: {}, user: {} });
    });
  });

  it('omits empty optional query params (no leaked empty strings)', () => {
    service.listEmployees({}).subscribe();

    const req = http.expectOne((r) => r.url === `${environment.apiBaseUrl}/employees`);
    expect(req.request.params.keys().length).toBe(0);
    req.flush(pageOf([]));
  });
});