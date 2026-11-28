import { Component } from '@angular/core';
import { ComponentFixture, TestBed } from '@angular/core/testing';
import { provideHttpClient, withInterceptors } from '@angular/common/http';
import { HttpTestingController, provideHttpClientTesting } from '@angular/common/http/testing';
import { ActivatedRoute, Router, convertToParamMap, provideRouter } from '@angular/router';
import { By } from '@angular/platform-browser';
import { describe, expect, it, vi } from 'vitest';

import { Role } from '@core/auth/permissions';
import { baseUrlInterceptor } from '@core/http/base-url.interceptor';
import { SessionService } from '@core/session/session.service';
import { SchoolYearResponse } from '@features/academic-calendar/academic-calendar.types';
import { CourseResponse, EnrollmentResponse, Page } from '@features/enrollment/enrollment.types';
import { environment } from '@env/environment';

import { EnrollmentsListComponent } from './enrollments-list.component';
import { MiCursoComponent } from '../teacher/mi-curso.component';

@Component({
  selector: 'stl-mi-curso',
  template: '<p data-testid="mi-curso-stub">Mi curso</p>',
})
class MiCursoStubComponent {}

const BASE = environment.apiBaseUrl;
const ACTIVE_YEAR_URL = `${BASE}/school-years?status=active&page=1&page_size=10`;
const ALL_YEARS_URL = `${BASE}/school-years?page=1`;
const TEACHER_ID = '00000000-0000-0000-0000-0000000000b1';
const MY_COURSE_ID = '00000000-0000-0000-0000-0000000000e1';
const OTHER_COURSE_ID = '00000000-0000-0000-0000-0000000000e2';
const ACTIVE_YEAR_ID = '00000000-0000-0000-0000-0000000000d2';
const OTHER_YEAR_ID = '00000000-0000-0000-0000-000000000099';
const RECENT_YEAR_ID = '00000000-0000-0000-0000-0000000000d3';

const enrollment = (id: string, courseId: string): EnrollmentResponse => ({
  id,
  student_id: '00000000-0000-0000-0000-0000000000d1',
  school_year_id: ACTIVE_YEAR_ID,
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
    school_year_id: ACTIVE_YEAR_ID,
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

const activeYear: SchoolYearResponse = {
  id: ACTIVE_YEAR_ID,
  code: '2026-2027',
  name: 'Año 2026',
  start_date: '2026-09-01',
  end_date: '2027-07-31',
  status: 'active',
  term_count: 3,
  open_terms: 1,
};

const otherYear: SchoolYearResponse = {
  id: OTHER_YEAR_ID,
  code: '2025-2026',
  name: 'Año 2025',
  start_date: '2025-09-01',
  end_date: '2026-07-31',
  status: 'closed',
  term_count: 3,
  open_terms: 1,
};

/** Sin años activos: el más reciente del catálogo manda. */
const recentClosedYear: SchoolYearResponse = {
  id: RECENT_YEAR_ID,
  code: '2027-2028',
  name: 'Año 2027',
  start_date: '2027-09-01',
  end_date: '2028-07-31',
  status: 'closed',
  term_count: 3,
  open_terms: 1,
};

const coursesUrl = (yearId = ACTIVE_YEAR_ID) =>
  `${BASE}/courses?school_year_id=${yearId}&page=1`;
const modalCoursesUrl = (yearId = ACTIVE_YEAR_ID) =>
  `${BASE}/courses?school_year_id=${yearId}&page=1&page_size=50`;

describe('EnrollmentsListComponent', () => {
  let fixture: ComponentFixture<EnrollmentsListComponent>;
  let http: HttpTestingController;
  let router: Router;

  afterEach(() => http?.verify());

  function query(selector: string): HTMLElement | null {
    return fixture.nativeElement.querySelector(selector) as HTMLElement | null;
  }

  function create(role: Role, queryParams: Record<string, string> = {}): void {
    sessionStorage.clear();
    TestBed.resetTestingModule();
    TestBed.configureTestingModule({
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
    }).overrideComponent(EnrollmentsListComponent, {
      remove: { imports: [MiCursoComponent] },
      add: { imports: [MiCursoStubComponent] },
    });
    router = TestBed.inject(Router);
    vi.spyOn(router, 'navigate').mockResolvedValue(true);
    TestBed.inject(SessionService).start({
      token: 'jwt-fake',
      username: role,
      expires_at: '2030-01-01T00:00:00Z',
      user_id: '00000000-0000-0000-0000-0000000000b0',
      employee_id: TEACHER_ID,
      email: `${role}@example.com`,
      role,
    });
    http = TestBed.inject(HttpTestingController);
    fixture = TestBed.createComponent(EnrollmentsListComponent);
  }

  /** Admin: aplica el año por defecto desde el catálogo, cursos y primera página. */
  function startAdmin(queryParams: Record<string, string> = {}): void {
    create(Role.Director, queryParams);
    fixture.detectChanges();
    if (!queryParams['school_year_id']) {
      http.expectOne(ALL_YEARS_URL).flush(pageOf([activeYear, otherYear]));
      http.expectNone(ACTIVE_YEAR_URL);
      http.expectOne(coursesUrl()).flush(pageOf([course(MY_COURSE_ID)]));
    } else {
      http.expectOne(ALL_YEARS_URL).flush(pageOf([activeYear, otherYear]));
      http.expectOne(coursesUrl(queryParams['school_year_id'])).flush(
        pageOf([course(MY_COURSE_ID)]),
      );
    }
    http
      .expectOne((request) => request.url === `${BASE}/enrollments`)
      .flush(pageOf([enrollment('e1', MY_COURSE_ID)]));
    fixture.detectChanges();
  }

  it('Teacher delega en <stl-mi-curso />: sin píldoras ni peticiones admin', () => {
    create(Role.Teacher);
    fixture.detectChanges();
    expect(query('[data-testid="mi-curso-stub"]')).not.toBeNull();
    expect(query('stl-section-tabs')).toBeNull();
    expect(query('[data-testid="desktop-table"]')).toBeNull();
    expect(query('[data-testid="filter-school-year"]')).toBeNull();
    http.expectNone(() => true);
  });

  it('admin renderiza tabla densa con columnas y filtros en query params', () => {
    startAdmin();
    expect(query('[data-testid="desktop-table"]')).not.toBeNull();
    const headers = Array.from(
      (fixture.nativeElement as HTMLElement).querySelectorAll<HTMLElement>(
        '[data-testid="desktop-table"] thead th',
      ),
    ).map((cell) => cell.textContent?.trim());
    expect(headers).toContain('Código');
    expect(headers).toContain('Curso / Sección');
    expect(headers).toContain('Año escolar');
    expect(query('[data-testid="filter-school-year"]')).not.toBeNull();
    expect(query('[data-testid="filter-course"]')).not.toBeNull();
    expect(query('[data-testid="filter-status"]')).not.toBeNull();
    expect(router.navigate).toHaveBeenCalledWith(
      [],
      expect.objectContaining({
        queryParams: expect.objectContaining({
          school_year_id: ACTIVE_YEAR_ID,
          status: 'active',
        }),
      }),
    );
  });

  it('ofrece todos los estados históricos y etiqueta los años cerrados', () => {
    startAdmin();
    const statusSelect = fixture.debugElement.query(
      By.css('[data-testid="filter-status"] select'),
    )?.nativeElement as HTMLSelectElement | undefined;
    const labels = Array.from(statusSelect?.options ?? []).map((option) =>
      (option.textContent ?? '').trim(),
    );
    expect(labels).toEqual(
      expect.arrayContaining(['Activa', 'Promovida', 'Repite', 'Graduada', 'Retirada', 'Todas']),
    );
    expect(fixture.nativeElement.textContent).toContain('Año 2025 (Cerrado)');
  });

  it('cambia el estado a Todas en año cerrado y restaura Activa al volver', () => {
    startAdmin();
    const form = fixture.componentInstance['filterForm'];

    form.controls.school_year_id.setValue(OTHER_YEAR_ID);
    http.expectOne(coursesUrl(OTHER_YEAR_ID)).flush(pageOf([course(MY_COURSE_ID)]));
    const closed = http.expectOne(
      (request) =>
        request.url === `${BASE}/enrollments` &&
        request.params.get('school_year_id') === OTHER_YEAR_ID,
    );
    expect(closed.request.params.get('status')).toBeNull();
    closed.flush(emptyEnrollments);
    expect(form.controls.status.value).toBe('');

    form.controls.school_year_id.setValue(ACTIVE_YEAR_ID);
    http.expectOne(coursesUrl()).flush(pageOf([course(MY_COURSE_ID)]));
    const active = http.expectOne(
      (request) =>
        request.url === `${BASE}/enrollments` && request.params.get('status') === 'active',
    );
    active.flush(emptyEnrollments);
    expect(form.controls.status.value).toBe('active');
    fixture.detectChanges();
    expect(router.navigate).toHaveBeenCalledWith(
      [],
      expect.objectContaining({ queryParams: expect.objectContaining({ status: 'active' }) }),
    );
  });

  it('ofrece promover la sección cuando el año filtrado está cerrado', () => {
    startAdmin({ school_year_id: OTHER_YEAR_ID, course_id: MY_COURSE_ID });
    expect(query('[data-testid="open-promote-batch"]')).not.toBeNull();
  });

  it('el filtro Estado envía status=withdrawn al servidor y actualiza la URL', () => {
    startAdmin();
    fixture.componentInstance['filterForm'].controls.status.setValue('withdrawn');
    fixture.detectChanges();
    const filtered = http.expectOne(
      (request) =>
        request.url === `${BASE}/enrollments` &&
        request.params.get('status') === 'withdrawn' &&
        request.params.get('school_year_id') === ACTIVE_YEAR_ID,
    );
    filtered.flush(emptyEnrollments);
    fixture.detectChanges();
    expect(query('[data-testid="empty"]')).not.toBeNull();
    expect(router.navigate).toHaveBeenCalledWith(
      [],
      expect.objectContaining({
        queryParams: expect.objectContaining({ status: 'withdrawn' }),
      }),
    );
  });

  it('el buscador/envía ?q= con debounce y conserva año y estado', async () => {
    startAdmin();
    fixture.componentInstance['searchControl'].setValue('Ada');
    await new Promise((resolve) => setTimeout(resolve, 350));
    fixture.detectChanges();
    const searched = http.expectOne(
      (request) =>
        request.url === `${BASE}/enrollments` &&
        request.params.get('q') === 'Ada' &&
        request.params.get('status') === 'active',
    );
    searched.flush(pageOf([enrollment('e1', MY_COURSE_ID)]));
    fixture.detectChanges();
    expect(query('[data-testid="desktop-table"] tbody tr')).not.toBeNull();
  });

  it('el código de la tabla usa nowrap/tabular y hay tarjetas en móvil', () => {
    startAdmin();
    const cell = query('[data-testid="desktop-table"] tbody tr td');
    expect(cell?.classList.contains('whitespace-nowrap')).toBe(true);
    expect(cell?.classList.contains('tabular-nums')).toBe(true);
    expect(query('[data-testid="mobile-view"] [data-testid="enrollment-card"]')).not.toBeNull();
  });

  it('respeta los filtros persistidos en query params al llegar', () => {
    startAdmin({
      school_year_id: OTHER_YEAR_ID,
      course_id: MY_COURSE_ID,
      status: 'withdrawn',
      q: 'Lovelace',
    });
    expect(
      fixture.componentInstance['filterForm'].getRawValue(),
    ).toMatchObject({
      school_year_id: OTHER_YEAR_ID,
      course_id: MY_COURSE_ID,
      status: 'withdrawn',
    });
    expect(fixture.componentInstance['searchTerm']()).toBe('Lovelace');
  });

  it('el modal + Nueva matrícula conserva cupos reales y el preselect de course_id', () => {
    ensureDialogPolyfill();
    create(Role.Director, { course_id: MY_COURSE_ID });
    fixture.detectChanges();
    http.expectOne(ALL_YEARS_URL).flush(pageOf([activeYear]));
    http.expectOne(coursesUrl()).flush(pageOf([course(MY_COURSE_ID)]));
    http
      .expectOne((request) => request.url === `${BASE}/enrollments`)
      .flush(emptyEnrollments);

    (query('[data-testid="open-create"]') as HTMLButtonElement).click();
    fixture.detectChanges();
    http.expectOne(ACTIVE_YEAR_URL).flush(pageOf([activeYear]));
    http.expectOne(modalCoursesUrl()).flush(
      pageOf([
        course(MY_COURSE_ID, { enrolled_count: 10 }),
        course(OTHER_COURSE_ID, { enrolled_count: 30 }),
      ]),
    );
    fixture.detectChanges();

    expect(fixture.componentInstance['createForm'].controls.course_id.value).toBe(MY_COURSE_ID);
    const options = Array.from(
      (fixture.nativeElement as HTMLElement).querySelectorAll<HTMLOptionElement>('#enrollment-course option'),
    );
    expect(options).toHaveLength(3);
    expect(options.find((option) => option.value === OTHER_COURSE_ID)?.disabled).toBe(true);
    expect(query('stl-student-picker')).not.toBeNull();
  });

  it('avisa si el nivel del curso elegido no es el esperado y exige confirmación', () => {
    startAdmin();
    (query('[data-testid="open-create"]') as HTMLButtonElement).click();
    fixture.detectChanges();
    http.expectOne(ACTIVE_YEAR_URL).flush(pageOf([activeYear]));
    http.expectOne(modalCoursesUrl()).flush(pageOf([course(MY_COURSE_ID)]));
    fixture.detectChanges();

    const form = fixture.componentInstance['createForm'];
    form.controls.course_id.setValue(MY_COURSE_ID);
    form.controls.student_id.setValue('student-1');
    fixture.detectChanges();

    const previous = {
      ...enrollment('old-1', MY_COURSE_ID),
      status: 'promoted',
      course: {
        ...enrollment('old-1', MY_COURSE_ID).course!,
        academic_level_id: 'level-5',
      },
    };
    http
      .expectOne(
        (r) =>
          r.url === `${BASE}/enrollments` && r.params.get('student_id') === 'student-1',
      )
      .flush(pageOf([previous]));
    http.expectOne(`${BASE}/academic-levels`).flush([
      {
        id: 'level-5',
        level_number: 5,
        name: '5.to Grado',
        stage: 'primary',
        grading_regime: 'qualitative_primary',
        stage_order: 2,
        is_active: true,
      },
      {
        id: '00000000-0000-0000-0000-0000000000d3',
        level_number: 1,
        name: '1er nivel',
        stage: 'primary',
        grading_regime: 'qualitative_primary',
        stage_order: 2,
        is_active: true,
      },
    ]);
    fixture.detectChanges();

    expect(query('[data-testid="expected-level-warning"]')).not.toBeNull();

    fixture.componentInstance['submitCreate']();
    expect(query('[data-testid="enrollment-success"]')).toBeNull();

    const confirm = query('[data-testid="expected-level-confirm"]') as HTMLInputElement;
    confirm.click();
    fixture.detectChanges();
    fixture.componentInstance['submitCreate']();
    http
      .expectOne((r) => r.method === 'POST' && r.url === `${BASE}/enrollments`)
      .flush(enrollment('new-1', MY_COURSE_ID));
    fixture.detectChanges();
  });

  it('Limpiar filtros restaura el año activo y mantiene el selector de cursos poblado', () => {
    startAdmin();
    const form = fixture.componentInstance['filterForm'];
    form.controls.course_id.setValue(MY_COURSE_ID);
    fixture.detectChanges();
    http
      .expectOne(
        (r) => r.url === `${BASE}/enrollments` && r.params.get('course_id') === MY_COURSE_ID,
      )
      .flush(emptyEnrollments);
    fixture.detectChanges();

    (query('[data-testid="clear-filters"]') as HTMLButtonElement).click();
    fixture.detectChanges();

    expect(form.controls.school_year_id.value).toBe(ACTIVE_YEAR_ID);
    expect(form.controls.course_id.value).toBe('');
    expect(form.controls.status.value).toBe('');
    expect(fixture.componentInstance['searchTerm']()).toBe('');

    http.expectOne(coursesUrl()).flush(pageOf([course(MY_COURSE_ID)]));
    fixture.detectChanges();
    const options = Array.from(
      (fixture.nativeElement as HTMLElement).querySelectorAll<HTMLOptionElement>(
        '#filter-enrollment-course option',
      ),
    ).map((option) => option.value);
    expect(options).toContain(MY_COURSE_ID);

    const reloaded = http.expectOne(
      (r) => r.url === `${BASE}/enrollments` && !r.params.has('course_id') && !r.params.has('status'),
    );
    expect(reloaded.request.params.get('school_year_id')).toBe(ACTIVE_YEAR_ID);
    expect(reloaded.request.params.get('page')).toBe('1');
    reloaded.flush(pageOf([enrollment('e1', MY_COURSE_ID)]));
    fixture.detectChanges();
    expect(router.navigate).toHaveBeenCalledWith(
      [],
      expect.objectContaining({
        queryParams: expect.objectContaining({
          school_year_id: ACTIVE_YEAR_ID,
          course_id: null,
          q: null,
        }),
      }),
    );
  });

  it('el selector de cursos sigue funcionando después de Limpiar filtros', () => {
    startAdmin();
    (query('[data-testid="clear-filters"]') as HTMLButtonElement).click();
    fixture.detectChanges();
    http.expectOne(coursesUrl()).flush(pageOf([course(MY_COURSE_ID)]));
    http
      .expectOne((r) => r.url === `${BASE}/enrollments` && !r.params.has('course_id'))
      .flush(emptyEnrollments);
    fixture.detectChanges();

    const select = query('#filter-enrollment-course') as HTMLSelectElement;
    select.value = MY_COURSE_ID;
    select.dispatchEvent(new Event('change'));
    fixture.detectChanges();

    const filtered = http.expectOne(
      (r) =>
        r.url === `${BASE}/enrollments` &&
        r.params.get('school_year_id') === ACTIVE_YEAR_ID &&
        r.params.get('course_id') === MY_COURSE_ID,
    );
    filtered.flush(emptyEnrollments);
    fixture.detectChanges();
    expect(fixture.componentInstance['filterForm'].controls.course_id.value).toBe(MY_COURSE_ID);
  });

  it('sin año activo preselecciona el más reciente y lo restaura al limpiar (sin doble carga)', () => {
    create(Role.Director);
    fixture.detectChanges();
    http.expectOne(ALL_YEARS_URL).flush(pageOf([otherYear, recentClosedYear]));
    http.expectNone(ACTIVE_YEAR_URL);
    http.expectOne(coursesUrl(RECENT_YEAR_ID)).flush(pageOf([course(MY_COURSE_ID)]));
    const first = http.expectOne(
      (r) => r.url === `${BASE}/enrollments` && r.params.get('school_year_id') === RECENT_YEAR_ID,
    );
    first.flush(emptyEnrollments);
    http.expectNone((r) => r.url === `${BASE}/enrollments`);
    fixture.detectChanges();
    expect(fixture.componentInstance['filterForm'].controls.school_year_id.value).toBe(
      RECENT_YEAR_ID,
    );

    (query('[data-testid="clear-filters"]') as HTMLButtonElement).click();
    fixture.detectChanges();
    expect(fixture.componentInstance['filterForm'].controls.school_year_id.value).toBe(
      RECENT_YEAR_ID,
    );
    http.expectOne(coursesUrl(RECENT_YEAR_ID)).flush(pageOf([course(MY_COURSE_ID)]));
    const second = http.expectOne(
      (r) => r.url === `${BASE}/enrollments` && r.params.get('school_year_id') === RECENT_YEAR_ID,
    );
    second.flush(emptyEnrollments);
    fixture.detectChanges();
    expect(router.navigate).toHaveBeenCalledWith(
      [],
      expect.objectContaining({
        queryParams: expect.objectContaining({ school_year_id: RECENT_YEAR_ID }),
      }),
    );
  });
});

function course(id: string, overrides: Partial<CourseResponse> = {}): CourseResponse {
  return {
    id,
    school_year_id: ACTIVE_YEAR_ID,
    academic_level_id: '00000000-0000-0000-0000-0000000000d3',
    section: 'A',
    homeroom_teacher_id: TEACHER_ID,
    max_capacity: 30,
    enrolled_count: 10,
    grading_regime: 'qualitative_primary',
    school_year: { id: ACTIVE_YEAR_ID, code: '2026', name: 'Año 2026' },
    academic_level: {
      id: '00000000-0000-0000-0000-0000000000d3',
      level_number: 1,
      name: '1er nivel',
      stage: 'primary',
      grading_regime: 'qualitative_primary',
    },
    homeroom_teacher: null,
    ...overrides,
  };
}
