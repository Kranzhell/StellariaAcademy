import { TestBed } from '@angular/core/testing';
import { provideHttpClient, withInterceptors } from '@angular/common/http';
import { HttpTestingController, provideHttpClientTesting } from '@angular/common/http/testing';

import { Role } from '@core/auth/permissions';
import { baseUrlInterceptor } from '@core/http/base-url.interceptor';
import { SessionService } from '@core/session/session.service';
import { CourseResponse } from '@features/enrollment/enrollment.types';
import { environment } from '@env/environment';

import { GradingScopeService, ScopeCourse, ScopeSubject } from './grading-scope.service';

const TEACHER_ID = '00000000-0000-0000-0000-0000000000b1';

const myScope = {
  stages: ['primary'],
  course_subjects: [
    {
      id: 'cs-1',
      course_id: 'course-1',
      course_section: 'A',
      level_name: '3.er Grado',
      subject_id: 's1',
      subject_name: 'Matemática',
      course_stage: 'primary',
      grading_regime: 'qualitative_primary',
      can_write: true,
      available_terms: [{ id: 'term-1', term_number: 1, name: null }],
    },
    {
      id: 'cs-2',
      course_id: 'course-1',
      course_section: 'A',
      level_name: '3.er Grado',
      subject_id: 's2',
      subject_name: 'Inglés',
      course_stage: 'primary',
      grading_regime: 'qualitative_primary',
      can_write: false,
      available_terms: [{ id: 'term-1', term_number: 1, name: null }],
    },
  ],
};

function course(id: string, homeroom: string | null = null): CourseResponse {
  return {
    id,
    school_year_id: 'year-1',
    academic_level_id: 'level-1',
    section: 'A',
    homeroom_teacher_id: homeroom,
    max_capacity: 30,
    grading_regime: 'qualitative_primary',
    school_year: null,
    academic_level: { id: 'level-1', name: '3.er Grado' } as CourseResponse['academic_level'],
    homeroom_teacher: null,
  };
}

describe('GradingScopeService', () => {
  let service: GradingScopeService;
  let http: HttpTestingController;

  function configure(role: Role): void {
    sessionStorage.clear();
    TestBed.configureTestingModule({
      providers: [
        provideHttpClient(withInterceptors([baseUrlInterceptor])),
        provideHttpClientTesting(),
      ],
    });
    TestBed.inject(SessionService).start({
      token: 'jwt-fake',
      username: role,
      expires_at: '2030-01-01T00:00:00Z',
      user_id: '00000000-0000-0000-0000-0000000000b0',
      employee_id: TEACHER_ID,
      email: `${role}@example.com`,
      role,
    });
    service = TestBed.inject(GradingScopeService);
    http = TestBed.inject(HttpTestingController);
  }

  afterEach(() => http.verify());

  it('teacher obtiene cursos y materias de my-scope, marcando la lectura por guía', () => {
    configure(Role.Teacher);
    let courses: ScopeCourse[] = [];
    service.courseOptions().subscribe((value) => (courses = value));
    const scopeRequest = http.expectOne(`${environment.apiBaseUrl}/my-scope`);
    http.expectNone(`${environment.apiBaseUrl}/courses?page=1&page_size=100`);
    scopeRequest.flush(myScope);

    expect(courses).toEqual([
      expect.objectContaining({
        id: 'course-1',
        label: '3.er Grado · Sección A',
        group: 'Primaria',
        school_year_id: null,
      }),
    ]);

    let subjects: ScopeSubject[] = [];
    service.courseSubjects('course-1').subscribe((value) => (subjects = value));
    expect(subjects.length).toBe(2);
    expect(subjects[0].can_write).toBe(true);
    expect(subjects[1].via_homeroom_view).toBe(true);
    expect(subjects[1].label).toContain('solo lectura');

    let selection: unknown = null;
    service.firstWritable().subscribe((value) => (selection = value));
    expect(selection).toEqual({
      course_id: 'course-1',
      course_subject_id: 'cs-1',
      term_id: 'term-1',
    });
  });

  it('openTermId prefiere el lapso abierto, cae al primero y devuelve null sin materia', () => {
    configure(Role.Teacher);
    const scopeWithOpenTerm = {
      ...myScope,
      course_subjects: [
        {
          ...myScope.course_subjects[0],
          available_terms: [
            { id: 'term-closed', term_number: 1, name: null, is_open: false },
            { id: 'term-open', term_number: 2, name: null, is_open: true },
          ],
        },
        {
          ...myScope.course_subjects[1],
          available_terms: [{ id: 'term-only', term_number: 1, name: null, is_open: false }],
        },
      ],
    };
    service.courseOptions().subscribe();
    http.expectOne(`${environment.apiBaseUrl}/my-scope`).flush(scopeWithOpenTerm);

    expect(service.openTermId('cs-1')).toBe('term-open');
    expect(service.openTermId('cs-2')).toBe('term-only');
    expect(service.openTermId('desconocida')).toBeNull();
  });

  it('director usa catálogos completos y no consulta my-scope', () => {
    configure(Role.Director);
    let courses: ScopeCourse[] = [];
    service.courseOptions().subscribe((value) => (courses = value));
    const catalogRequest = http.expectOne(`${environment.apiBaseUrl}/courses?page=1&page_size=100`);
    http.expectNone(`${environment.apiBaseUrl}/my-scope`);
    catalogRequest.flush({
      items: [course('course-1'), course('course-2')],
      page: 1,
      page_size: 100,
      total_pages: 1,
      total_items: 2,
    });
    expect(courses.length).toBe(2);
  });

  it('director expone la especialidad de las materias del catálogo', () => {
    configure(Role.Director);
    let subjects: ScopeSubject[] = [];
    service.courseSubjects('course-1').subscribe((value) => (subjects = value));
    http.expectOne(`${environment.apiBaseUrl}/courses/course-1/subjects?page=1`).flush({
      items: [
        {
          id: 'cs-1',
          course_id: 'course-1',
          subject_id: 's1',
          weekly_hours: 4,
          report_card_order: null,
          grading_regime: 'qualitative_primary',
          subject: { id: 's1', code: 'MAT', name: 'Matemática', is_specialty: false },
        },
        {
          id: 'cs-2',
          course_id: 'course-1',
          subject_id: 's2',
          weekly_hours: 2,
          report_card_order: 1,
          grading_regime: 'qualitative_primary',
          subject: { id: 's2', code: 'MUS', name: 'Música', is_specialty: true },
        },
      ],
      page: 1,
      page_size: 100,
      total_pages: 1,
      total_items: 2,
    });

    expect(subjects.map((subject) => subject.is_specialty)).toEqual([false, true]);
    expect(subjects[0].terms).toEqual([]);
  });

  it('teacher solo ve en boletines el curso donde es guía', () => {
    configure(Role.Teacher);
    let courses: ScopeCourse[] = [];
    service.reportCardCourseOptions().subscribe((value) => (courses = value));
    // El servicio root precarga el alcance del docente para el Shell.
    http.expectOne(`${environment.apiBaseUrl}/my-scope`).flush(myScope);
    http
      .expectOne(`${environment.apiBaseUrl}/courses?page=1&page_size=100`)
      .flush({
        items: [course('mine', TEACHER_ID), course('other', 'another-employee')],
        page: 1,
        page_size: 100,
        total_pages: 1,
        total_items: 2,
      });
    expect(courses.map((value) => value.id)).toEqual(['mine']);
  });
});
