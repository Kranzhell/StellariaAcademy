import { ComponentFixture, TestBed } from '@angular/core/testing';
import { provideHttpClient, withInterceptors } from '@angular/common/http';
import { HttpTestingController, provideHttpClientTesting } from '@angular/common/http/testing';
import { provideRouter } from '@angular/router';
import { By } from '@angular/platform-browser';

import { baseUrlInterceptor } from '@core/http/base-url.interceptor';
import { resetTestSession } from '@core/errors/api-error';
import { SessionService } from '@core/session/session.service';
import { CourseResponse } from '@features/enrollment/enrollment.types';
import { ReportCardResponse } from '@features/grading/grading.types';
import { environment } from '@env/environment';

import { ReportCardComponent } from './report-card.component';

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
          quantitative_final: null,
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
        final_grade: null,
        final_letter: 'A',
        remediation_grade: null,
        remediation_date: null,
        remediation_notes: null,
        calculated_at: '2026-11-15T00:00:00Z',
        closed_at: '2026-11-15T00:00:00Z',
        closed_by_employee_id: null,
      },
    },
  ],
  integral_letter: 'A',
  general_average: null,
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

describe('ReportCardComponent', () => {
  let fixture: ComponentFixture<ReportCardComponent>;
  let http: HttpTestingController;

  // `SessionService` se hidrata de sessionStorage: sin limpiarlo, un spec
  // anterior con sesión Teacher filtra el curso por homeroom y este suite
  // deja de recibir la petición de lapsos (flaky por orden de ejecución).
  beforeEach(() => resetTestSession());
  afterEach(() => resetTestSession());

  async function createComponent(): Promise<void> {
    await TestBed.configureTestingModule({
      imports: [ReportCardComponent],
      providers: [
        provideHttpClient(withInterceptors([baseUrlInterceptor])),
        provideHttpClientTesting(),
        provideRouter([]),
      ],
    }).compileComponents();
    TestBed.inject(SessionService).start({
      token: 'jwt-test',
      username: 'director',
      expires_at: '2030-01-01T00:00:00Z',
      user_id: '00000000-0000-0000-0000-000000000001',
      employee_id: null,
      email: 'director@example.com',
      role: 'director',
    });
    fixture = TestBed.createComponent(ReportCardComponent);
    http = TestBed.inject(HttpTestingController);
    fixture.detectChanges();
    http
      .expectOne((request) => request.url === `${environment.apiBaseUrl}/courses`)
      .flush({
        items: [course],
        page: 1,
        page_size: 25,
        total_pages: 1,
        total_items: 1,
      });
  }

  async function selectCourseAndEnrollment(): Promise<void> {
    const component = fixture.componentInstance as ReportCardComponent;
    component['form'].controls.course_id.setValue('course-1');
    http
      .expectOne(`${environment.apiBaseUrl}/enrollments?course_id=course-1&page=1`)
      .flush({
        items: [
          {
            id: 'enr-1',
            student_id: 'student-1',
            school_year_id: 'year-1',
            course_id: 'course-1',
            status: 'active',
            enrollment_date: '2026-09-01',
            withdrawal_date: null,
            student: { id: 'student-1', student_code: 'EST-1' },
            course: null,
          },
        ],
        page: 1,
        page_size: 25,
        total_pages: 1,
        total_items: 1,
      });
    http.expectOne(`${environment.apiBaseUrl}/school-years/year-1/terms`).flush(terms);
    component['form'].controls.enrollment_id.setValue('enr-1');
    http.expectOne(`${environment.apiBaseUrl}/enrollments/enr-1/report-card`).flush(report);
    fixture.detectChanges();
  }

  afterEach(() => http.verify());

  it('carga el boletín al elegir la matrícula y ordena las materias', async () => {
    await createComponent();
    await selectCourseAndEnrollment();

    const root = fixture.nativeElement as HTMLElement;
    const text = root.textContent ?? '';
    expect(root.querySelector('[data-testid="report-card-table"]')).not.toBeNull();
    expect(text).toContain('Ana Pérez');
    expect(text).toContain('Matemática');
    expect(root.querySelector('[data-testid="integral-letter"]')).not.toBeNull();
    expect(root.querySelector('[data-testid="homeroom-badge"]')).not.toBeNull();
  });

  it('preselecciona el lapso abierto', async () => {
    await createComponent();
    await selectCourseAndEnrollment();

    const component = fixture.componentInstance as ReportCardComponent;
    expect(component['form'].controls.term_id.value).toBe('term-2');
  });

  it('muestra el error report_card_incomplete', async () => {
    await createComponent();
    const component = fixture.componentInstance as ReportCardComponent;
    component['form'].controls.course_id.setValue('course-1');
    http
      .expectOne(`${environment.apiBaseUrl}/enrollments?course_id=course-1&page=1`)
      .flush({ items: [], page: 1, page_size: 25, total_pages: 0, total_items: 0 });
    http.expectOne(`${environment.apiBaseUrl}/school-years/year-1/terms`).flush(terms);
    component['form'].controls.enrollment_id.setValue('enr-1');
    http
      .expectOne(`${environment.apiBaseUrl}/enrollments/enr-1/report-card`)
      .flush(
        { error: 'report_card_incomplete', description: 'missing terms' },
        { status: 409, statusText: 'Conflict' },
      );
    fixture.detectChanges();

    expect(
      fixture.debugElement.query(By.css('[data-testid="report-card-error"]')).nativeElement
        .textContent,
    ).toContain('3 lapsos cerrados');
  });

  it('descarga el boletín individual con el lapso elegido', async () => {
    await createComponent();
    await selectCourseAndEnrollment();
    const blob = new Blob(['%PDF-1.7'], { type: 'application/pdf' });

    fixture.debugElement
      .query(By.css('[data-testid="download-student-pdf"]'))
      .nativeElement.click();
    const request = http.expectOne(
      (req) => req.url === `${environment.apiBaseUrl}/enrollments/enr-1/report-card/pdf`,
    );
    expect(request.request.method).toBe('GET');
    expect(request.request.responseType).toBe('blob');
    expect(request.request.params.get('term_id')).toBe('term-2');
    request.flush(blob, {
      headers: { 'Content-Disposition': 'attachment; filename="boletin-EST-1-lapso-2.pdf"' },
    });
    fixture.detectChanges();
  });

  it('descarga el lote de la sección', async () => {
    await createComponent();
    await selectCourseAndEnrollment();

    fixture.debugElement
      .query(By.css('[data-testid="download-section-pdf"]'))
      .nativeElement.click();
    const request = http.expectOne(
      (req) => req.url === `${environment.apiBaseUrl}/courses/course-1/report-cards/pdf`,
    );
    expect(request.request.params.get('term_id')).toBe('term-2');
    request.flush(new Blob(['%PDF-1.7'], { type: 'application/pdf' }));
    fixture.detectChanges();
  });

  it('muestra el mensaje real del backend cuando la descarga falla', async () => {
    await createComponent();
    await selectCourseAndEnrollment();

    fixture.debugElement
      .query(By.css('[data-testid="download-section-pdf"]'))
      .nativeElement.click();
    http.expectOne(
      (req) => req.url === `${environment.apiBaseUrl}/courses/course-1/report-cards/pdf`,
    ).flush(
      new Blob([
        JSON.stringify({
          error: 'course_no_active_enrollments',
          description: 'The course has no active enrollments',
        }),
      ]),
      { status: 409, statusText: 'Conflict' },
    );
    await new Promise((resolve) => setTimeout(resolve, 0));
    fixture.detectChanges();

    expect(
      fixture.debugElement.query(By.css('[data-testid="download-error"]')).nativeElement
        .textContent,
    ).toContain('The course has no active enrollments');
  });
});
