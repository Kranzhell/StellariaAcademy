import { ComponentFixture, TestBed } from '@angular/core/testing';
import { provideHttpClient, withInterceptors } from '@angular/common/http';
import { HttpTestingController, provideHttpClientTesting } from '@angular/common/http/testing';
import { ActivatedRoute, convertToParamMap, provideRouter } from '@angular/router';
import { By } from '@angular/platform-browser';
import { of } from 'rxjs';

import { baseUrlInterceptor } from '@core/http/base-url.interceptor';
import { resetTestSession } from '@core/errors/api-error';
import { SchoolBrand, SchoolBrandService } from '@core/nav/school-brand.service';
import { SessionService } from '@core/session/session.service';
import { CourseResponse, EnrollmentResponse } from '@features/enrollment/enrollment.types';
import { ReportCardResponse } from '@features/grading/grading.types';
import { environment } from '@env/environment';

import { ReportCardComponent } from './report-card.component';

const api = environment.apiBaseUrl;

const course: CourseResponse = {
  id: 'course-1',
  school_year_id: 'year-1',
  academic_level_id: 'level-1',
  section: 'A',
  homeroom_teacher_id: null,
  homeroom_teacher: null,
  max_capacity: 30,
  grading_regime: 'qualitative_primary',
  school_year: null,
  academic_level: {
    id: 'level-1',
    level_number: 4,
    name: '4.to Grado',
    stage: 'primary',
    grading_regime: 'qualitative_primary',
  },
};

const oldCourse: CourseResponse = {
  ...course,
  id: 'course-old',
  school_year_id: 'year-0',
  academic_level: { ...course.academic_level!, name: '3.er Grado' },
};

const teacherCourse: CourseResponse = {
  ...course,
  homeroom_teacher_id: 'emp-1',
};

const preschoolCourse: CourseResponse = {
  ...course,
  id: 'course-preschool-u',
  section: 'U',
  academic_level: {
    id: 'level-preschool',
    level_number: 1,
    name: 'Preescolar 1',
    stage: 'preschool',
    grading_regime: 'descriptive',
  },
};

const activeYear = {
  id: 'year-1',
  code: '2026-2027',
  name: 'Año Escolar 2026-2027',
  start_date: '2026-09-01',
  end_date: '2027-07-31',
  status: 'active' as const,
};

const enrollment: EnrollmentResponse = {
  id: 'enr-1',
  student_id: 'student-1',
  school_year_id: 'year-1',
  course_id: 'course-1',
  status: 'active',
  enrollment_date: '2026-09-01',
  withdrawal_date: null,
  student: {
    id: 'student-1',
    student_code: 'EST-1',
    first_names: 'Ana',
    last_names: 'Pérez',
  },
  course: null,
};

const report: ReportCardResponse = {
  enrollment_id: 'enr-1',
  student: {
    id: 'student-1',
    student_code: 'EST-1',
    first_names: 'Ana',
    last_names: 'Pérez',
  },
  course: {
    id: 'course-1',
    section: 'A',
    school_year_id: 'year-1',
    academic_level_id: 'level-1',
    academic_level_name: '4.to Grado',
    stage: 'primary',
    grading_regime: 'qualitative_primary',
  },
  terms: [
    { id: 'term-1', term_number: 1, name: 'Primer Lapso' },
    { id: 'term-2', term_number: 2, name: 'Segundo Lapso' },
    { id: 'term-3', term_number: 3, name: 'Tercer Lapso', is_open: true },
  ],
  subjects: [
    {
      course_subject_id: 'cs-1',
      subject_id: 's-1',
      subject_name: 'Matemática',
      report_card_order: 1,
      term_results: [
        {
          term_id: 'term-1',
          term_number: 1,
          qualitative_ebra: 'E',
          descriptive_summary: null,
        },
      ],
      annual_result: {
        id: 'annual-1',
        enrollment_id: 'enr-1',
        course_subject_id: 'cs-1',
        status: 'passed',
        regular_grade: '3.67',
        final_letter: 'A',
        calculated_at: '2026-11-15T00:00:00Z',
        closed_at: '2026-11-15T00:00:00Z',
        closed_by_employee_id: null,
      },
    },
  ],
  integral_letter: 'A',
  via_homeroom_view: true,
};

const terms = [
  {
    id: 'term-1',
    school_year_id: 'year-1',
    term_number: 1,
    name: 'Primer Lapso',
    start_date: '2026-09-01',
    end_date: '2026-12-20',
    is_open: false,
    force_open: false,
  },
  {
    id: 'term-2',
    school_year_id: 'year-1',
    term_number: 2,
    name: 'Segundo Lapso',
    start_date: '2027-01-10',
    end_date: '2027-04-20',
    is_open: true,
    force_open: false,
  },
  {
    id: 'term-3',
    school_year_id: 'year-1',
    term_number: 3,
    name: 'Tercer Lapso',
    start_date: '2027-05-01',
    end_date: '2027-08-20',
    is_open: false,
    force_open: false,
  },
];

function enrollmentPage(
  items: EnrollmentResponse[] = [enrollment],
  totalItems = items.length,
): object {
  return {
    items,
    page: 1,
    page_size: 25,
    total_pages: items.length ? 1 : 0,
    total_items: totalItems,
  };
}

interface Setup {
  readonly role?: 'director' | 'teacher';
  readonly employeeId?: string | null;
  readonly courses?: CourseResponse[];
  readonly activeYearId?: string | null;
  readonly brand?: SchoolBrand;
}

describe('ReportCardComponent', () => {
  let fixture: ComponentFixture<ReportCardComponent>;
  let http: HttpTestingController;

  // `SessionService` se hidrata de sessionStorage: sin limpiarlo, un spec
  // anterior con sesión Teacher filtra el curso por homeroom y este suite
  // deja de recibir la petición de lapsos (flaky por orden de ejecución).
  beforeEach(() => {
    resetTestSession();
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
  });
  afterEach(() => resetTestSession());

  async function createComponent(
    setup: Setup = {},
    queryParams: Record<string, string> = {},
  ): Promise<void> {
    const role = setup.role ?? 'director';
    const brand = setup.brand ?? { name: 'Colegio Stellaria', logoUrl: null };
    await TestBed.configureTestingModule({
      imports: [ReportCardComponent],
      providers: [
        provideHttpClient(withInterceptors([baseUrlInterceptor])),
        provideHttpClientTesting(),
        provideRouter([]),
        {
          provide: ActivatedRoute,
          useValue: { snapshot: { queryParamMap: convertToParamMap(queryParams) } },
        },
        { provide: SchoolBrandService, useValue: { brand$: of(brand) } },
      ],
    }).compileComponents();
    TestBed.inject(SessionService).start({
      token: 'jwt-test',
      username: role,
      expires_at: '2030-01-01T00:00:00Z',
      user_id: '00000000-0000-0000-0000-000000000001',
      employee_id: setup.employeeId ?? (role === 'teacher' ? 'emp-1' : null),
      email: `${role}@example.com`,
      role,
    });
    fixture = TestBed.createComponent(ReportCardComponent);
    http = TestBed.inject(HttpTestingController);
    fixture.detectChanges();
    http.expectOne((request) => request.url === `${api}/courses`).flush({
      items: setup.courses ?? [course],
      page: 1,
      page_size: 25,
      total_pages: 1,
      total_items: (setup.courses ?? [course]).length,
    });
    const yearId = setup.activeYearId === undefined ? 'year-1' : setup.activeYearId;
    http.expectOne((request) => request.url === `${api}/school-years`).flush({
      items: yearId ? [{ ...activeYear, id: yearId }] : [],
      page: 1,
      page_size: 10,
      total_pages: yearId ? 1 : 0,
      total_items: yearId ? 1 : 0,
    });
    fixture.detectChanges();
  }

  function component(): ReportCardComponent {
    return fixture.componentInstance;
  }

  function root(): HTMLElement {
    return fixture.nativeElement as HTMLElement;
  }

  function selectCourse(
    id = 'course-1',
    page: object = enrollmentPage(),
    yearId = 'year-1',
  ): void {
    component()['form'].controls.course_id.setValue(id);
    http.expectOne(`${api}/enrollments?course_id=${id}&page=1`).flush(page);
    http.expectOne(`${api}/school-years/${yearId}/terms`).flush(terms);
    fixture.detectChanges();
  }

  function selectEnrollment(card: ReportCardResponse = report): void {
    component()['form'].controls.enrollment_id.setValue('enr-1');
    http.expectOne(`${api}/enrollments/enr-1/report-card`).flush(card);
    fixture.detectChanges();
  }

  async function selectCourseAndEnrollment(card: ReportCardResponse = report): Promise<void> {
    selectCourse();
    selectEnrollment(card);
    await fixture.whenStable();
    fixture.detectChanges();
  }

  afterEach(() => http.verify());

  it('no renderiza el nav de secciones de calificaciones', async () => {
    await createComponent();
    expect(root().querySelector('nav[aria-label="Secciones de calificaciones"]')).toBeNull();
  });

  it('muestra apellidos y nombres en el selector de matrícula, no el código', async () => {
    await createComponent();
    selectCourse();
    const options = component()['enrollmentOptions']();
    expect(options).toEqual([{ value: 'enr-1', label: 'Pérez, Ana' }]);
    expect(options[0]?.label).not.toContain('EST-1');
  });

  it('carga el boletín al elegir la matrícula y ordena las materias', async () => {
    await createComponent();
    await selectCourseAndEnrollment();

    expect(root().querySelector('[data-testid="report-card-table"]')).not.toBeNull();
    expect(root().textContent).toContain('Ana Pérez');
    expect(root().textContent).toContain('Matemática');
    expect(root().querySelector('[data-testid="integral-letter"]')).not.toBeNull();
    expect(root().querySelector('[data-testid="homeroom-badge"]')).not.toBeNull();
  });

  it('preselecciona el lapso abierto', async () => {
    await createComponent();
    await selectCourseAndEnrollment();

    expect(component()['form'].controls.term_id.value).toBe('term-2');
  });

  it('muestra el error report_card_incomplete', async () => {
    await createComponent();
    selectCourse('course-1', enrollmentPage([], 0));
    component()['form'].controls.enrollment_id.setValue('enr-1');
    http.expectOne(`${api}/enrollments/enr-1/report-card`).flush(
      { error: 'report_card_incomplete', description: 'missing terms' },
      { status: 409, statusText: 'Conflict' },
    );
    fixture.detectChanges();

    expect(
      fixture.debugElement.query(By.css('[data-testid="report-card-error"]')).nativeElement
        .textContent,
    ).toContain('3 lapsos cerrados');
  });

  it('muestra EBRA y el literal integral del grado', async () => {
    await createComponent();
    await selectCourseAndEnrollment(report);

    expect(root().querySelector('.stl-badge--grade-excelente')?.textContent).toContain('E');
    expect(root().querySelector('.stl-badge--final-a')?.textContent).toContain('A');
    expect(root().querySelector('[data-testid="integral-letter"]')).not.toBeNull();
  });

  it('muestra el progreso descriptivo y la observación sin números', async () => {
    const descriptive: ReportCardResponse = {
      ...report,
      course: { ...report.course, grading_regime: 'descriptive', stage: 'preschool' },
      subjects: [
        {
          ...report.subjects[0],
          term_results: [
            {
              term_id: 'term-1',
              term_number: 1,
              qualitative_ebra: null,
              descriptive_summary: 'consolidated',
            },
          ],
          annual_result: { ...report.subjects[0].annual_result!, status: 'promoted', final_letter: null },
        },
      ],
      integral_letter: null,
    };
    await createComponent();
    await selectCourseAndEnrollment(descriptive);

    expect(root().querySelector('.stl-badge--progress-consolidated')?.textContent).toContain(
      'Consolidado',
    );
    expect(root().textContent).toContain('consolidated');
    expect(root().textContent).toContain('Promovido');
  });

  it('filtra los cursos por el año escolar activo', async () => {
    await createComponent({ courses: [course, oldCourse], activeYearId: 'year-1' });

    expect(component()['courseOptions']().map((option) => option.value)).toEqual(['course-1']);
  });

  it('muestra todos los cursos cuando no hay año escolar activo', async () => {
    await createComponent({ courses: [course, oldCourse], activeYearId: null });

    expect(component()['courseOptions']().map((option) => option.value)).toEqual([
      'course-old',
      'course-1',
    ]);
  });

  it('agrupa el selector de cursos por etapa y lee la sección U como Única', async () => {
    const primaryUnique: CourseResponse = { ...course, id: 'course-primary-u', section: 'U' };
    const primaryB: CourseResponse = { ...course, id: 'course-primary-b', section: 'B' };
    const preschoolA: CourseResponse = { ...preschoolCourse, id: 'course-preschool-a', section: 'A' };
    await createComponent({
      courses: [primaryB, preschoolA, primaryUnique, preschoolCourse],
      activeYearId: 'year-1',
    });

    const options = component()['courseOptions']();
    expect(options.map((option) => option.group)).toEqual([
      'Preescolar',
      'Preescolar',
      'Primaria',
      'Primaria',
    ]);
    expect(options.map((option) => option.label)).toEqual([
      'Preescolar 1 · Sección Única',
      'Preescolar 1 · Sección A',
      '4.to Grado · Sección Única',
      '4.to Grado · Sección B',
    ]);

    const groups = Array.from(root().querySelectorAll('#report-card-course optgroup')).map(
      (group) => group.getAttribute('label'),
    );
    expect(groups).toEqual(['Preescolar', 'Primaria']);
    expect(
      root().querySelector('#report-card-course optgroup[label="Preescolar"] option')?.textContent,
    ).toContain('Sección Única');
  });

  it('incluye el año en el grupo cuando conviven varios años escolares', async () => {
    const current: CourseResponse = {
      ...course,
      school_year: {
        id: 'year-1',
        code: '2026-2027',
        name: 'Año Escolar 2026-2027',
        status: 'active',
      },
    };
    const closed: CourseResponse = {
      ...preschoolCourse,
      id: 'course-preschool-old',
      school_year_id: 'year-0',
      school_year: {
        id: 'year-0',
        code: '2025-2026',
        name: 'Año Escolar 2025-2026',
        status: 'closed',
      },
    };
    await createComponent({ courses: [current, closed], activeYearId: null });

    expect(component()['courseOptions']().map((option) => option.group)).toEqual([
      'Preescolar · Año Escolar 2025-2026 (Cerrado)',
      'Primaria · Año Escolar 2026-2027',
    ]);
  });

  it('fija el curso como etiqueta estática para el docente guía con un solo curso', async () => {
    await createComponent({
      role: 'teacher',
      employeeId: 'emp-1',
      courses: [teacherCourse],
    });
    http.expectOne(`${api}/enrollments?course_id=course-1&page=1`).flush(enrollmentPage());
    http.expectOne((request) => request.url === `${api}/my-scope`).flush({
      stages: ['primary'],
      course_subjects: [],
      is_homeroom: true,
    });
    fixture.detectChanges();

    expect(root().querySelector('[data-testid="fixed-course"]')?.textContent).toContain(
      '4.to Grado',
    );
    expect(root().querySelector('#report-card-course')).toBeNull();
    expect(component()['form'].controls.course_id.value).toBe('course-1');
  });

  it('muestra empty state y no abre el diálogo cuando el curso no tiene matrículas activas', async () => {
    await createComponent();
    selectCourse('course-1', enrollmentPage([], 0));

    expect(root().querySelector('[data-testid="batch-empty"]')?.textContent).toContain(
      'Este curso no tiene matrículas activas.',
    );
    const batchButton = fixture.debugElement.query(
      By.css('[data-testid="download-section-pdf"]'),
    );
    expect(batchButton).toBeNull();
  });

  it('el diálogo muestra el número real de boletines y el lapso', async () => {
    await createComponent();
    selectCourse('course-1', enrollmentPage([enrollment, { ...enrollment, id: 'enr-2' }, { ...enrollment, id: 'enr-3' }], 3));

    fixture.debugElement.query(By.css('[data-testid="download-section-pdf"]')).nativeElement.click();
    fixture.detectChanges();

    const dialogText = root().querySelector('stl-confirm-dialog')?.textContent ?? '';
    expect(dialogText).toContain('3 boletines');
    expect(dialogText).toContain('Segundo Lapso');
    expect(component()['batchDialogOpen']()).toBe(true);
  });

  it('confirma el lote con el lapso seleccionado', async () => {
    await createComponent();
    await selectCourseAndEnrollment();
    const blob = new Blob(['%PDF-1.7'], { type: 'application/pdf' });

    fixture.debugElement.query(By.css('[data-testid="download-section-pdf"]')).nativeElement.click();
    fixture.detectChanges();
    fixture.debugElement.query(By.css('[data-testid="confirm-neutral"]')).nativeElement.click();

    const request = http.expectOne(
      (req) => req.url === `${api}/courses/course-1/report-cards/pdf`,
    );
    expect(request.request.params.get('term_id')).toBe('term-2');
    request.flush(blob, {
      headers: { 'Content-Disposition': 'attachment; filename="boletines.pdf"' },
    });
    fixture.detectChanges();
    expect(component()['batchDialogOpen']()).toBe(false);
  });

  it('muestra un mensaje accionable ante un error LAN y permite reintentar', async () => {
    await createComponent();
    await selectCourseAndEnrollment();

    fixture.debugElement.query(By.css('[data-testid="download-section-pdf"]')).nativeElement.click();
    fixture.detectChanges();
    fixture.debugElement.query(By.css('[data-testid="confirm-neutral"]')).nativeElement.click();
    http.expectOne((req) => req.url === `${api}/courses/course-1/report-cards/pdf`).flush(
      new Blob(['Network failure'], { type: 'text/plain' }),
      { status: 0, statusText: 'Unknown Error' },
    );
    await fixture.whenStable();
    fixture.detectChanges();

    const errorText = root().querySelector('[data-testid="confirm-error"]')?.textContent ?? '';
    expect(errorText).toContain('conexión');
    expect(errorText).toContain('LAN');
    expect(component()['batchDialogOpen']()).toBe(true);
    expect(component()['submitting']()).toBe(false);
  });

  it('pinta el membrete con el logo y el nombre de la escuela', async () => {
    await createComponent({
      brand: { name: 'U.E. Los Estudiantes', logoUrl: 'http://localhost:3000/api/v1/school-profile/logo' },
    });
    await selectCourseAndEnrollment();

    const logo = root().querySelector('[data-testid="report-card-document"] img.stl-report-logo');
    expect(logo).not.toBeNull();
    expect(logo?.getAttribute('src')).toContain('/school-profile/logo');
    expect(root().textContent).toContain('U.E. Los Estudiantes');
  });

  it('usa el icono SVG cuando la escuela no tiene logo', async () => {
    await createComponent({ brand: { name: 'Colegio Stellaria', logoUrl: null } });
    await selectCourseAndEnrollment();

    expect(
      root().querySelector('[data-testid="report-card-document"] stl-icon[name="school"]'),
    ).not.toBeNull();
    expect(root().querySelector('[data-testid="report-card-document"] img')).toBeNull();
    expect(root().textContent).toContain('Colegio Stellaria');
  });

  it('descarga el boletín individual con el lapso elegido', async () => {
    await createComponent();
    await selectCourseAndEnrollment();
    const blob = new Blob(['%PDF-1.7'], { type: 'application/pdf' });

    fixture.debugElement
      .query(By.css('[data-testid="download-student-pdf"]'))
      .nativeElement.click();
    const request = http.expectOne(
      (req) => req.url === `${api}/enrollments/enr-1/report-card/pdf`,
    );
    expect(request.request.method).toBe('GET');
    expect(request.request.responseType).toBe('blob');
    expect(request.request.params.get('term_id')).toBe('term-2');
    request.flush(blob, {
      headers: { 'Content-Disposition': 'attachment; filename="boletin-EST-1-lapso-2.pdf"' },
    });
    fixture.detectChanges();
  });

  it('muestra el mensaje real del backend cuando la descarga falla', async () => {
    await createComponent();
    await selectCourseAndEnrollment();

    fixture.debugElement
      .query(By.css('[data-testid="download-student-pdf"]'))
      .nativeElement.click();
    http.expectOne(
      (req) => req.url === `${api}/enrollments/enr-1/report-card/pdf`,
    ).flush(
      new Blob([
        JSON.stringify({
          error: 'course_no_active_enrollments',
          description: 'The course has no active enrollments',
        }),
      ]),
      { status: 409, statusText: 'Conflict' },
    );
    await fixture.whenStable();
    fixture.detectChanges();

    expect(
      fixture.debugElement.query(By.css('[data-testid="download-error"]')).nativeElement
        .textContent,
    ).toContain('The course has no active enrollments');
  });

  // ── Deep-link exacto desde «Mi Curso» (Bloque 7) ──────────────────────────

  it('abre el deep-link con el curso y la matrícula de la URL sin duplicar el boletín', async () => {
    await createComponent({}, { course_id: 'course-1', enrollment_id: 'enr-1' });

    http.expectOne(`${api}/enrollments?course_id=course-1&page=1`).flush(enrollmentPage());
    http.expectOne((request) => request.url === `${api}/school-years/year-1/terms`).flush(terms);
    fixture.detectChanges();

    expect(component()['form'].controls.course_id.value).toBe('course-1');
    expect(component()['form'].controls.enrollment_id.value).toBe('enr-1');

    http.expectOne(`${api}/enrollments/enr-1/report-card`).flush(report);
    fixture.detectChanges();
    await fixture.whenStable();

    // `emitEvent: false` + llamada explícita: una sola petición de boletín.
    http.expectNone((request) => request.url.endsWith('/report-card'));
    expect(root().textContent).toContain('Ana Pérez');
    expect(component()['form'].controls.term_id.value).toBe('term-2');
  });

  it('ignora un course_id inválido y cede a la preselección del curso visible', async () => {
    await createComponent(
      { role: 'teacher', employeeId: 'emp-1', courses: [teacherCourse] },
      { course_id: 'course-invalido', enrollment_id: 'enr-1' },
    );

    http.expectOne(`${api}/enrollments?course_id=course-1&page=1`).flush(enrollmentPage());
    http.expectOne((request) => request.url === `${api}/my-scope`).flush({
      stages: ['primary'],
      course_subjects: [],
      is_homeroom: true,
    });
    fixture.detectChanges();
    await fixture.whenStable();

    expect(component()['form'].controls.course_id.value).toBe('course-1');
    expect(component()['fixedCourse']()).toBe(true);
    http.expectNone((request) => request.url.endsWith('/report-card'));
  });

  it('no carga el boletín cuando el enrollment_id de la URL no está en el curso', async () => {
    await createComponent({}, { course_id: 'course-1', enrollment_id: 'enr-invalido' });

    http.expectOne(`${api}/enrollments?course_id=course-1&page=1`).flush(enrollmentPage());
    http.expectOne((request) => request.url === `${api}/school-years/year-1/terms`).flush(terms);
    fixture.detectChanges();
    await fixture.whenStable();

    expect(component()['form'].controls.course_id.value).toBe('course-1');
    expect(component()['form'].controls.enrollment_id.value).toBe('');
    expect(component()['report']()).toBeNull();
    http.expectNone((request) => request.url.endsWith('/report-card'));
  });
});
