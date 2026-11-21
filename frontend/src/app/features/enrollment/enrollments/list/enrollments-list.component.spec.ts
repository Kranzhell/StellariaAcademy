import { ComponentFixture, TestBed } from '@angular/core/testing';
import { provideHttpClient, withInterceptors } from '@angular/common/http';
import { HttpTestingController, provideHttpClientTesting } from '@angular/common/http/testing';
import { provideRouter, ActivatedRoute, convertToParamMap } from '@angular/router';
import { By } from '@angular/platform-browser';

import { Role } from '@core/auth/permissions';
import { baseUrlInterceptor } from '@core/http/base-url.interceptor';
import { SessionService } from '@core/session/session.service';
import { SchoolYearResponse } from '@features/academic-calendar/academic-calendar.types';
import { CourseResponse, EnrollmentResponse, Page } from '@features/enrollment/enrollment.types';
import { environment } from '@env/environment';

import { EnrollmentsListComponent } from './enrollments-list.component';

const enrollment = (id: string, courseId: string): EnrollmentResponse => ({
  id,
  student_id: '00000000-0000-0000-0000-0000000000d1',
  school_year_id: '00000000-0000-0000-0000-0000000000d2',
  course_id: courseId,
  status: 'active',
  enrollment_date: '2026-09-01',
  withdrawal_date: null,
  student: {
    id: '00000000-0000-0000-0000-0000000000d1',
    student_code: 'EST-1',
    first_names: 'Ada',
    last_names: 'Lovelace',
  },
  course: {
    id: courseId,
    section: 'A',
    school_year_id: '00000000-0000-0000-0000-0000000000d2',
    academic_level_id: '00000000-0000-0000-0000-0000000000d3',
    academic_level_name: '1er nivel',
    school_year_name: 'Año 2026',
  },
});

function pageOf<T>(items: T[], page = 1, totalPages = 1): Page<T> {
  return {
    items,
    page,
    page_size: 25,
    total_pages: totalPages,
    total_items: items.length,
  };
}

/** Hace falta en jsdom: el <dialog> nativo no implementa showModal/close. */
function ensureDialogPolyfill(): void {
  if (!HTMLDialogElement.prototype.showModal) {
    HTMLDialogElement.prototype.showModal = function (): void {
      this.setAttribute('open', '');
    };
  }
  if (!HTMLDialogElement.prototype.close) {
    HTMLDialogElement.prototype.close = function (): void {
      this.removeAttribute('open');
    };
  }
}

const emptyEnrollments = pageOf<EnrollmentResponse>([]);
const TEACHER_ID = '00000000-0000-0000-0000-0000000000b1';
const MY_COURSE_ID = '00000000-0000-0000-0000-0000000000e1';
const OTHER_COURSE_ID = '00000000-0000-0000-0000-0000000000e2';
const ACTIVE_YEAR_ID = '00000000-0000-0000-0000-0000000000d2';
const OTHER_YEAR_ID = '00000000-0000-0000-0000-000000000099';

const activeYear: SchoolYearResponse = {
  id: ACTIVE_YEAR_ID,
  code: '2026-2027',
  name: 'Año 2026',
  start_date: '2026-09-01',
  end_date: '2027-07-31',
  status: 'active',
};

const schoolYearsUrl = `${environment.apiBaseUrl}/school-years?status=active&page=1&page_size=10`;
const coursesUrl = (yearId = ACTIVE_YEAR_ID) =>
  `${environment.apiBaseUrl}/courses?school_year_id=${yearId}&page=1&page_size=50`;

/** Abre el modal y resuelve las dos peticiones de dependencias (año + cursos). */
function openCreateWithOptions(
  fixture: ComponentFixture<EnrollmentsListComponent>,
  http: HttpTestingController,
  courses: CourseResponse[],
): void {
  fixture.debugElement.query(By.css('[data-testid="open-create"]')).nativeElement.click();
  fixture.detectChanges();
  http.expectOne(schoolYearsUrl).flush(pageOf([activeYear]));
  http.expectOne(coursesUrl()).flush(pageOf(courses));
  fixture.detectChanges();
}

describe('EnrollmentsListComponent', () => {
  let fixture: ComponentFixture<EnrollmentsListComponent>;
  let http: HttpTestingController;

  async function createComponent(
    role?: Role,
    queryParams: Record<string, string> = {},
  ): Promise<void> {
    sessionStorage.clear();
    await TestBed.configureTestingModule({
      imports: [EnrollmentsListComponent],
      providers: [
        provideHttpClient(withInterceptors([baseUrlInterceptor])),
        provideHttpClientTesting(),
        provideRouter([]),
        {
          provide: ActivatedRoute,
          useValue: { snapshot: { queryParamMap: convertToParamMap(queryParams) } },
        },
      ],
    }).compileComponents();
    if (role) {
      TestBed.inject(SessionService).start({
        token: 'jwt-fake',
        username: 'teacher',
        expires_at: '2030-01-01T00:00:00Z',
        user_id: '00000000-0000-0000-0000-0000000000b0',
        employee_id: TEACHER_ID,
        email: `${role}@example.com`,
        role,
      });
    }
    fixture = TestBed.createComponent(EnrollmentsListComponent);
    http = TestBed.inject(HttpTestingController);
  }

  afterEach(() => http.verify());

  it('fetches only enrollments on init when role is Teacher (server applies scope)', async () => {
    await createComponent(Role.Teacher);
    fixture.detectChanges();
    const enrollReq = http.expectOne(`${environment.apiBaseUrl}/enrollments?page=1&page_size=25`);
    expect(enrollReq.request.method).toBe('GET');
    enrollReq.flush(emptyEnrollments);
  });

  it('fetches enrollments on init when role is Director', async () => {
    await createComponent(Role.Director);
    fixture.detectChanges();
    http.expectOne(`${environment.apiBaseUrl}/enrollments?page=1&page_size=25`).flush(emptyEnrollments);
  });

  it('shows the scope-filter banner when role is Teacher', async () => {
    await createComponent(Role.Teacher);
    fixture.detectChanges();
    http.expectOne(`${environment.apiBaseUrl}/enrollments?page=1&page_size=25`).flush(emptyEnrollments);
    fixture.detectChanges();
    expect(
      fixture.debugElement.query(By.css('[data-testid="homeroom-filter-banner"]')),
    ).not.toBeNull();
  });

  it('does not filter enrollments client-side (the server already scoped the response)', async () => {
    await createComponent(Role.Teacher);
    fixture.detectChanges();
    http.expectOne(`${environment.apiBaseUrl}/enrollments?page=1&page_size=25`).flush(
      pageOf([
        enrollment('00000000-0000-0000-0000-0000000000f1', MY_COURSE_ID),
        enrollment('00000000-0000-0000-0000-0000000000f2', OTHER_COURSE_ID),
      ]),
    );
    fixture.detectChanges();
    const cards = fixture.debugElement.queryAll(By.css('a[href*="/enrollment/enrollments/"]'));
    expect(cards.length).toBe(2);
  });

  it('preselects the course from ?course_id when it belongs to the active year', async () => {
    ensureDialogPolyfill();
    await createComponent(Role.Director, { course_id: MY_COURSE_ID });
    fixture.detectChanges();
    http
      .expectOne(`${environment.apiBaseUrl}/enrollments?page=1&page_size=25`)
      .flush(emptyEnrollments);

    openCreateWithOptions(fixture, http, [course(MY_COURSE_ID)]);

    expect(fixture.componentInstance['createForm'].controls.course_id.value).toBe(MY_COURSE_ID);
  });

  it('clears a preselected course that does not belong to the active year', async () => {
    ensureDialogPolyfill();
    await createComponent(Role.Director, { course_id: MY_COURSE_ID });
    fixture.detectChanges();
    http
      .expectOne(`${environment.apiBaseUrl}/enrollments?page=1&page_size=25`)
      .flush(emptyEnrollments);

    openCreateWithOptions(fixture, http, [course(OTHER_COURSE_ID, OTHER_YEAR_ID)]);

    expect(fixture.componentInstance['createForm'].controls.course_id.value).toBe('');
  });

  it('loads only courses of the active year and disables full courses', async () => {
    ensureDialogPolyfill();
    await createComponent(Role.Director);
    fixture.detectChanges();
    http
      .expectOne(`${environment.apiBaseUrl}/enrollments?page=1&page_size=25`)
      .flush(emptyEnrollments);

    const available = { ...course(MY_COURSE_ID), enrolled_count: 10 };
    const full = { ...course(OTHER_COURSE_ID), enrolled_count: 30 };
    openCreateWithOptions(fixture, http, [available, full]);

    const options = fixture.debugElement.queryAll(By.css('#enrollment-course option'));
    expect(options).toHaveLength(3); // placeholder + 2 cursos
    const availableOption = options.find(
      (option) => option.nativeElement.value === MY_COURSE_ID,
    );
    const fullOption = options.find((option) => option.nativeElement.value === OTHER_COURSE_ID);
    expect(availableOption?.nativeElement.disabled).toBe(false);
    expect(availableOption?.nativeElement.textContent).toContain('1er nivel «A» · 10/30 cupos');
    expect(fullOption?.nativeElement.disabled).toBe(true);
    expect(fullOption?.nativeElement.textContent).toContain('30/30 cupos');
    expect(http.match((request) => request.url.includes('/people/search'))).toHaveLength(0);
  });

  it('renders student, course and school year names', async () => {
    await createComponent(Role.Director);
    fixture.detectChanges();
    http
      .expectOne(`${environment.apiBaseUrl}/enrollments?page=1&page_size=25`)
      .flush(pageOf([enrollment('00000000-0000-0000-0000-0000000000f1', MY_COURSE_ID)]));
    fixture.detectChanges();
    const text = fixture.nativeElement.textContent as string;
    expect(text).toContain('Lovelace, Ada');
    expect(text).toContain('1er nivel · Sección A');
    expect(text).toContain('Año 2026');
  });

  it('sends the search term to the server after debounce (no client-side filtering)', async () => {
    await createComponent(Role.Director);
    fixture.detectChanges();
    http
      .expectOne(`${environment.apiBaseUrl}/enrollments?page=1&page_size=25`)
      .flush(pageOf([enrollment('00000000-0000-0000-0000-0000000000f1', MY_COURSE_ID)]));
    fixture.detectChanges();

    const component = fixture.componentInstance;
    component['searchControl'].setValue('activa');
    await new Promise((resolve) => setTimeout(resolve, 350));
    fixture.detectChanges();

    const searchRequest = http.expectOne(
      (request) =>
        request.url === `${environment.apiBaseUrl}/enrollments` &&
        request.params.get('q') === 'activa',
    );
    expect(searchRequest.request.params.get('page')).toBe('1');
    searchRequest.flush(
      pageOf([enrollment('00000000-0000-0000-0000-0000000000f1', MY_COURSE_ID)]),
    );
    fixture.detectChanges();
    expect(
      fixture.debugElement.queryAll(By.css('a[href*="/enrollment/enrollments/"]')).length,
    ).toBe(1);

    component['searchControl'].setValue('retirada');
    await new Promise((resolve) => setTimeout(resolve, 350));
    fixture.detectChanges();

    const noMatchesRequest = http.expectOne(
      (request) =>
        request.url === `${environment.apiBaseUrl}/enrollments` &&
        request.params.get('q') === 'retirada',
    );
    noMatchesRequest.flush(emptyEnrollments);
    fixture.detectChanges();
    expect(fixture.debugElement.query(By.css('[data-testid="no-matches"]'))).not.toBeNull();
  });
});

function course(id: string, schoolYearId = ACTIVE_YEAR_ID): CourseResponse {
  return {
    id,
    school_year_id: schoolYearId,
    academic_level_id: '00000000-0000-0000-0000-0000000000d3',
    section: 'A',
    homeroom_teacher_id: TEACHER_ID,
    max_capacity: 30,
    grading_regime: 'qualitative_primary',
    school_year: { id: schoolYearId, code: '2026', name: 'Año 2026' },
    academic_level: {
      id: '00000000-0000-0000-0000-0000000000d3',
      level_number: 1,
      name: '1er nivel',
      stage: 'primary',
      grading_regime: 'qualitative_primary',
    },
    homeroom_teacher: null,
  };
}
