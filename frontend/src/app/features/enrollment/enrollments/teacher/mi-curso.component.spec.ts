import { ComponentFixture, TestBed } from '@angular/core/testing';
import { provideHttpClient, withInterceptors } from '@angular/common/http';
import { HttpTestingController, provideHttpClientTesting } from '@angular/common/http/testing';
import { Router, provideRouter } from '@angular/router';
import { By } from '@angular/platform-browser';
import { beforeEach, describe, expect, it, vi } from 'vitest';

import { Role } from '@core/auth/permissions';
import { baseUrlInterceptor } from '@core/http/base-url.interceptor';
import { SessionService } from '@core/session/session.service';
import { CourseResponse, EnrollmentResponse, Page } from '@features/enrollment/enrollment.types';
import { environment } from '@env/environment';

import { MiCursoComponent } from './mi-curso.component';

const BASE = environment.apiBaseUrl;
const YEAR_URL = `${BASE}/school-years?status=active&page=1&page_size=10`;
const TEACHER_ID = '00000000-0000-0000-0000-0000000000b1';
const MY_COURSE_ID = '00000000-0000-0000-0000-0000000000e1';
const OTHER_COURSE_ID = '00000000-0000-0000-0000-0000000000e2';
const YEAR_ID = 'year-1';
const ENROLLMENT_ID = '00000000-0000-0000-0000-0000000000f1';

const activeYear = {
  items: [
    {
      id: YEAR_ID,
      code: '2026-2027',
      name: 'Año Escolar 2026-2027',
      start_date: '2026-09-01',
      end_date: '2027-07-31',
      status: 'active' as const,
    },
  ],
  page: 1,
  page_size: 10,
  total_pages: 1,
  total_items: 1,
};

function page<T>(items: T[], pageNumber = 1, totalPages = 1): Page<T> {
  return {
    items,
    page: pageNumber,
    page_size: 25,
    total_pages: totalPages,
    total_items: items.length,
  };
}

function course(id: string, overrides: Partial<CourseResponse> = {}): CourseResponse {
  return {
    id,
    school_year_id: YEAR_ID,
    academic_level_id: 'level-1',
    section: 'A',
    homeroom_teacher_id: TEACHER_ID,
    max_capacity: 30,
    enrolled_count: 28,
    grading_regime: 'qualitative_primary',
    school_year: { id: YEAR_ID, code: '2026-2027', name: 'Año Escolar 2026-2027' },
    academic_level: {
      id: 'level-1',
      level_number: 4,
      name: '4.to Grado',
      stage: 'primary',
      grading_regime: 'qualitative_primary',
    },
    homeroom_teacher: null,
    ...overrides,
  };
}

function enrollment(overrides: Partial<EnrollmentResponse> = {}): EnrollmentResponse {
  return {
    id: ENROLLMENT_ID,
    student_id: 'student-1',
    school_year_id: YEAR_ID,
    course_id: MY_COURSE_ID,
    status: 'active',
    enrollment_date: '2026-09-01',
    withdrawal_date: null,
    student: {
      id: 'student-1',
      student_code: 'PRI-001',
      first_names: 'Ada',
      last_names: 'Lovelace',
    },
    course: {
      id: MY_COURSE_ID,
      section: 'A',
      school_year_id: YEAR_ID,
      academic_level_id: 'level-1',
      academic_level_name: '4.to Grado',
      school_year_name: 'Año Escolar 2026-2027',
    },
    ...overrides,
  };
}

describe('MiCursoComponent', () => {
  let fixture: ComponentFixture<MiCursoComponent>;
  let http: HttpTestingController;
  let router: Router;

  beforeEach(() => {
    sessionStorage.clear();
    TestBed.configureTestingModule({
      imports: [MiCursoComponent],
      providers: [
        provideRouter([]),
        provideHttpClient(withInterceptors([baseUrlInterceptor])),
        provideHttpClientTesting(),
      ],
    });
    TestBed.inject(SessionService).start({
      token: 'jwt-fake',
      username: 'docente',
      expires_at: '2030-01-01T00:00:00Z',
      user_id: '00000000-0000-0000-0000-0000000000b0',
      employee_id: TEACHER_ID,
      email: 'docente@example.com',
      role: Role.Teacher,
    });
    http = TestBed.inject(HttpTestingController);
    router = TestBed.inject(Router);
    vi.spyOn(router, 'navigate').mockResolvedValue(true);
  });

  afterEach(() => http.verify());

  function query(selector: string): HTMLElement | null {
    return fixture.nativeElement.querySelector(selector) as HTMLElement | null;
  }

  function start(): void {
    fixture = TestBed.createComponent(MiCursoComponent);
    fixture.detectChanges();
    http.expectOne(YEAR_URL).flush(activeYear);
  }

  function loadCourses(courses: CourseResponse[], yearId = YEAR_ID): void {
    start();
    http.expectOne(`${BASE}/courses?school_year_id=${yearId}&page=1`).flush(page(courses));
    fixture.detectChanges();
  }

  function loadEnrollments(items: EnrollmentResponse[], courseId = MY_COURSE_ID): void {
    http
      .expectOne(
        (request) =>
          request.url === `${BASE}/enrollments` &&
          request.params.get('course_id') === courseId,
      )
      .flush(page(items));
    fixture.detectChanges();
  }

  it('con un solo curso guía muestra la etiqueta fija y el contador real', () => {
    loadCourses([course(MY_COURSE_ID)]);
    expect(query('[data-testid="fixed-course"]')).not.toBeNull();
    expect(query('[data-testid="course-label"]')?.textContent).toContain('4.to Grado «A»');
    expect(query('[data-testid="course-count"]')?.textContent).toContain('28 / 30');
    expect(query('[data-testid="context-label"]')?.textContent).toContain(
      'Año Escolar 2026-2027',
    );
    expect(query('stl-section-tabs')).toBeNull();

    loadEnrollments([enrollment()]);
    expect(query('[data-testid="desktop-table"] tbody tr')?.textContent).toContain(
      'Lovelace, Ada',
    );
    expect(query('[data-testid="desktop-table"] tbody tr')?.textContent).not.toContain(
      'Año Escolar',
    );
  });

  it('con varios cursos guía muestra el selector y recarga al cambiar de curso', () => {
    const second = course(OTHER_COURSE_ID, {
      section: 'B',
      academic_level: {
        id: 'level-2',
        level_number: 5,
        name: '5.to Grado',
        stage: 'primary',
        grading_regime: 'qualitative_primary',
      },
    });
    loadCourses([course(MY_COURSE_ID), second]);
    expect(query('[data-testid="course-select"]')).not.toBeNull();
    expect(query('[data-testid="fixed-course"]')).toBeNull();
    loadEnrollments([enrollment()]);

    fixture.componentInstance['courseControl'].setValue(OTHER_COURSE_ID);
    fixture.detectChanges();
    const switched = http.expectOne(
      (request) =>
        request.url === `${BASE}/enrollments` &&
        request.params.get('course_id') === OTHER_COURSE_ID,
    );
    switched.flush(page([]));
    fixture.detectChanges();
    expect(query('[data-testid="empty"]')).not.toBeNull();
  });

  it('envía ?q= al servidor tras debounce, sin filtrado en cliente', async () => {
    loadCourses([course(MY_COURSE_ID)]);
    loadEnrollments([enrollment()]);

    fixture.componentInstance['searchControl'].setValue('lovelace');
    await new Promise((resolve) => setTimeout(resolve, 350));
    fixture.detectChanges();

    const search = http.expectOne(
      (request) =>
        request.url === `${BASE}/enrollments` && request.params.get('q') === 'lovelace',
    );
    expect(search.request.params.get('school_year_id')).toBe(YEAR_ID);
    search.flush(page([enrollment()]));
    fixture.detectChanges();
    expect(fixture.nativeElement.querySelectorAll('[data-testid="desktop-table"] tbody tr')).toHaveLength(1);
  });

  it('la columna Código usa whitespace-nowrap y tabular-nums', () => {
    loadCourses([course(MY_COURSE_ID)]);
    loadEnrollments([enrollment()]);
    const cell = query('[data-testid="desktop-table"] tbody tr td');
    expect(cell?.classList.contains('whitespace-nowrap')).toBe(true);
    expect(cell?.classList.contains('tabular-nums')).toBe(true);
    expect(cell?.textContent).toContain('PRI-001');
  });

  it('el botón Boletín abre el report-card con course_id y enrollment_id', () => {
    loadCourses([course(MY_COURSE_ID)]);
    loadEnrollments([enrollment()]);
    (query('[data-testid="open-report-card"]') as HTMLButtonElement).click();
    expect(router.navigate).toHaveBeenCalledWith(['/grading/report-card'], {
      queryParams: { course_id: MY_COURSE_ID, enrollment_id: ENROLLMENT_ID },
    });
    const studentLink = query('[data-testid="view-student"]');
    expect(studentLink?.getAttribute('href')).toContain('/directory/students/student-1');
  });

  it('en móvil muestra tarjetas con las mismas acciones', () => {
    loadCourses([course(MY_COURSE_ID)]);
    loadEnrollments([enrollment()]);
    expect(query('[data-testid="mobile-view"]')).not.toBeNull();
    const card = query('[data-testid="enrollment-card"]');
    expect(card?.textContent).toContain('Lovelace, Ada');
    expect(card?.querySelector('[data-testid="open-report-card-mobile"]')).not.toBeNull();
  });

  it('sin año activo consulta los cursos sin filtro de año', () => {
    fixture = TestBed.createComponent(MiCursoComponent);
    fixture.detectChanges();
    http.expectOne(YEAR_URL).flush(page([]));
    http.expectOne(`${BASE}/courses?page=1`).flush(page([course(MY_COURSE_ID)]));
    const request = http.expectOne(
      (req) => req.url === `${BASE}/enrollments` && !req.params.has('school_year_id'),
    );
    request.flush(page([enrollment()]));
    fixture.detectChanges();
    expect(query('[data-testid="context-label"]')?.textContent).toContain('Año escolar vigente');
    expect(query('[data-testid="desktop-table"] tbody tr')).not.toBeNull();
  });

  it('muestra un error accionable cuando falla la red', () => {
    start();
    http.expectOne(`${BASE}/courses?school_year_id=${YEAR_ID}&page=1`).error(
      new ProgressEvent('error'),
      { status: 0, statusText: 'Unknown Error' },
    );
    fixture.detectChanges();
    expect(query('[data-testid="load-error"]')?.textContent).toContain(
      'No se pudo conectar con el servidor',
    );
    (query('[data-testid="load-error"] button') as HTMLButtonElement).click();
    http.expectOne(YEAR_URL).flush(activeYear);
    http.expectOne(`${BASE}/courses?school_year_id=${YEAR_ID}&page=1`).flush(page([]));
    fixture.detectChanges();
    expect(query('[data-testid="load-error"]')).toBeNull();
  });
});
