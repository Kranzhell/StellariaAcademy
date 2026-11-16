import { provideHttpClient, withInterceptors } from '@angular/common/http';
import { HttpTestingController, provideHttpClientTesting } from '@angular/common/http/testing';
import { TestBed } from '@angular/core/testing';

import { baseUrlInterceptor } from '@core/http/base-url.interceptor';
import { environment } from '@env/environment';

import {
  AvailableTeachersParams,
  CreateCourseInput,
  CreateCourseSubjectInput,
  CreateEnrollmentInput,
  CreateSpecialistAssignmentInput,
  CreateSubjectInput,
  CreateTeacherAssignmentInput,
  DeleteSpecialistAssignmentParams,
  UpdateCourseInput,
  UpdateCourseSubjectInput,
  UpdateEnrollmentStatusInput,
  UpdateSubjectInput,
  UpdateTeacherAssignmentInput,
} from './enrollment.types';
import { EnrollmentService } from './enrollment.service';

describe('EnrollmentService', () => {
  let service: EnrollmentService;
  let http: HttpTestingController;

  beforeEach(() => {
    TestBed.configureTestingModule({
      providers: [
        EnrollmentService,
        provideHttpClient(withInterceptors([baseUrlInterceptor])),
        provideHttpClientTesting(),
      ],
    });
    service = TestBed.inject(EnrollmentService);
    http = TestBed.inject(HttpTestingController);
  });

  afterEach(() => http.verify());

  // ── Subjects ─────────────────────────────────────────────────────────────

  it('POSTs /subjects on createSubject', () => {
    const input: CreateSubjectInput = { name: 'Matemáticas' };
    service.createSubject(input).subscribe();
    const req = http.expectOne(`${environment.apiBaseUrl}/subjects`);
    expect(req.request.method).toBe('POST');
    expect(req.request.body).toEqual(input);
    req.flush({ id: 's1' });
  });

  it('PATCHes /subjects/{id} on updateSubject', () => {
    const input: UpdateSubjectInput = { name: 'Matemáticas I' };
    service.updateSubject('s1', input).subscribe();
    const req = http.expectOne(`${environment.apiBaseUrl}/subjects/s1`);
    expect(req.request.method).toBe('PATCH');
    expect(req.request.body).toEqual(input);
    req.flush({ id: 's1' });
  });

  it('DELETEs /subjects/{id} on deleteSubject', () => {
    service.deleteSubject('s1').subscribe();
    const req = http.expectOne(`${environment.apiBaseUrl}/subjects/s1`);
    expect(req.request.method).toBe('DELETE');
    req.flush(null);
  });

  // ── Courses ──────────────────────────────────────────────────────────────

  it('POSTs /courses on createCourse', () => {
    const input: CreateCourseInput = {
      school_year_id: 'sy1',
      academic_level_id: 'al1',
      max_capacity: 30,
    };
    service.createCourse(input).subscribe();
    const req = http.expectOne(`${environment.apiBaseUrl}/courses`);
    expect(req.request.method).toBe('POST');
    expect(req.request.body).toEqual(input);
    req.flush({ id: 'c1' });
  });

  it('PATCHes /courses/{id} on updateCourse', () => {
    const input: UpdateCourseInput = { max_capacity: 35 };
    service.updateCourse('c1', input).subscribe();
    const req = http.expectOne(`${environment.apiBaseUrl}/courses/c1`);
    expect(req.request.method).toBe('PATCH');
    expect(req.request.body).toEqual(input);
    req.flush({ id: 'c1' });
  });

  it('DELETEs /courses/{id} on deleteCourse', () => {
    service.deleteCourse('c1').subscribe();
    const req = http.expectOne(`${environment.apiBaseUrl}/courses/c1`);
    expect(req.request.method).toBe('DELETE');
    req.flush(null);
  });

  it('listCourses forwards page and page_size as query params', () => {
    service.listCourses({ page: 2, page_size: 10 }).subscribe();
    const req = http.expectOne(
      (r) =>
        r.url === `${environment.apiBaseUrl}/courses` &&
        r.params.get('page') === '2' &&
        r.params.get('page_size') === '10',
    );
    req.flush({ items: [], page: 2, page_size: 10, total_pages: 1, total_items: 0 });
  });

  // ── Course subjects ─────────────────────────────────────────────────────

  it('POSTs /courses/{id}/subjects on createCourseSubject', () => {
    const input: CreateCourseSubjectInput = { subject_id: 's1', weekly_hours: 4 };
    service.createCourseSubject('c1', input).subscribe();
    const req = http.expectOne(`${environment.apiBaseUrl}/courses/c1/subjects`);
    expect(req.request.method).toBe('POST');
    expect(req.request.body).toEqual(input);
    req.flush({ id: 'cs1' });
  });

  it('PATCHes /courses/{id}/subjects/{course_subject_id} on updateCourseSubject', () => {
    const input: UpdateCourseSubjectInput = { weekly_hours: 6 };
    service.updateCourseSubject('c1', 'cs1', input).subscribe();
    const req = http.expectOne(`${environment.apiBaseUrl}/courses/c1/subjects/cs1`);
    expect(req.request.method).toBe('PATCH');
    expect(req.request.body).toEqual(input);
    req.flush({ id: 'cs1' });
  });

  it('DELETEs /courses/{id}/subjects/{course_subject_id} on deleteCourseSubject', () => {
    service.deleteCourseSubject('c1', 'cs1').subscribe();
    const req = http.expectOne(`${environment.apiBaseUrl}/courses/c1/subjects/cs1`);
    expect(req.request.method).toBe('DELETE');
    req.flush(null);
  });

  // ── Teacher assignments ─────────────────────────────────────────────────

  it('POSTs /teacher-assignments on createTeacherAssignment', () => {
    const input: CreateTeacherAssignmentInput = {
      course_subject_id: 'cs1',
      employee_id: 'e1',
    };
    service.createTeacherAssignment(input).subscribe();
    const req = http.expectOne(`${environment.apiBaseUrl}/teacher-assignments`);
    expect(req.request.method).toBe('POST');
    expect(req.request.body).toEqual(input);
    req.flush({ id: 'ta1' });
  });

  it('PATCHes /teacher-assignments/{id} on updateTeacherAssignment', () => {
    const input: UpdateTeacherAssignmentInput = { role: 'co_teacher' };
    service.updateTeacherAssignment('ta1', input).subscribe();
    const req = http.expectOne(`${environment.apiBaseUrl}/teacher-assignments/ta1`);
    expect(req.request.method).toBe('PATCH');
    expect(req.request.body).toEqual(input);
    req.flush({ id: 'ta1' });
  });

  it('DELETEs /teacher-assignments/{id} on deleteTeacherAssignment', () => {
    service.deleteTeacherAssignment('ta1').subscribe();
    const req = http.expectOne(`${environment.apiBaseUrl}/teacher-assignments/ta1`);
    expect(req.request.method).toBe('DELETE');
    req.flush(null);
  });

  // ── Specialist assignments (especialista del año) ────────────────────────

  it('GETs /specialist-assignments with the school year', () => {
    service.listSpecialistAssignments({ school_year_id: 'sy1', page: 1, page_size: 50 }).subscribe();
    const req = http.expectOne(
      `${environment.apiBaseUrl}/specialist-assignments?school_year_id=sy1&page=1&page_size=50`,
    );
    expect(req.request.method).toBe('GET');
    req.flush({ items: [], page: 1, page_size: 50, total_pages: 0, total_items: 0 });
  });

  it('POSTs /specialist-assignments on createSpecialistAssignment', () => {
    const input: CreateSpecialistAssignmentInput = {
      school_year_id: 'sy1',
      subject_id: 's1',
      employee_id: 'e1',
    };
    service.createSpecialistAssignment(input).subscribe();
    const req = http.expectOne(`${environment.apiBaseUrl}/specialist-assignments`);
    expect(req.request.method).toBe('POST');
    expect(req.request.body).toEqual(input);
    req.flush({ subject: { id: 's1' }, employee: { id: 'e1' }, course_subjects: 2 });
  });

  it('DELETEs /specialist-assignments with year, subject and employee', () => {
    const params: DeleteSpecialistAssignmentParams = {
      school_year_id: 'sy1',
      subject_id: 's1',
      employee_id: 'e1',
    };
    service.deleteSpecialistAssignment(params).subscribe();
    const req = http.expectOne(
      `${environment.apiBaseUrl}/specialist-assignments?school_year_id=sy1&subject_id=s1&employee_id=e1`,
    );
    expect(req.request.method).toBe('DELETE');
    req.flush(null);
  });

  it('GETs the available teachers of a year', () => {
    const params: AvailableTeachersParams = {
      school_year_id: 'sy1',
      for: 'specialist',
      exclude_course_id: 'c1',
    };
    service.availableTeachers(params).subscribe();
    const req = http.expectOne(
      `${environment.apiBaseUrl}/specialist-assignments/available-teachers?school_year_id=sy1&for=specialist&exclude_course_id=c1`,
    );
    expect(req.request.method).toBe('GET');
    req.flush([]);
  });

  // ── Enrollments ──────────────────────────────────────────────────────────

  it('POSTs /enrollments on createEnrollment', () => {
    const input: CreateEnrollmentInput = {
      student_id: 'st1',
      school_year_id: 'sy1',
      course_id: 'c1',
    };
    service.createEnrollment(input).subscribe();
    const req = http.expectOne(`${environment.apiBaseUrl}/enrollments`);
    expect(req.request.method).toBe('POST');
    expect(req.request.body).toEqual(input);
    req.flush({ id: 'en1' });
  });

  it('PATCHes /enrollments/{id} with status on updateEnrollmentStatus', () => {
    const input: UpdateEnrollmentStatusInput = { status: 'withdrawn', withdrawal_date: '2026-08-15' };
    service.updateEnrollmentStatus('en1', input).subscribe();
    const req = http.expectOne(`${environment.apiBaseUrl}/enrollments/en1`);
    expect(req.request.method).toBe('PATCH');
    expect(req.request.body).toEqual(input);
    req.flush({ id: 'en1' });
  });

  it('DELETEs /enrollments/{id} on deleteEnrollment', () => {
    service.deleteEnrollment('en1').subscribe();
    const req = http.expectOne(`${environment.apiBaseUrl}/enrollments/en1`);
    expect(req.request.method).toBe('DELETE');
    req.flush(null);
  });
});
