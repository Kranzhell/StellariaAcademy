import { ComponentFixture, TestBed } from '@angular/core/testing';
import { provideHttpClient, withInterceptors } from '@angular/common/http';
import { HttpTestingController, provideHttpClientTesting } from '@angular/common/http/testing';
import { provideRouter, Router } from '@angular/router';
import { By } from '@angular/platform-browser';
import { vi } from 'vitest';

import { SessionService } from '@core/session/session.service';
import { baseUrlInterceptor } from '@core/http/base-url.interceptor';
import { CourseResponse } from '@features/enrollment/enrollment.types';
import { AnnualResultResponse, GradingPage } from '@features/grading/grading.types';
import { environment } from '@env/environment';

import { AnnualResultsListComponent } from './annual-results-list.component';

const course: CourseResponse = {
  id: 'course-1',
  school_year_id: 'year-1',
  academic_level_id: 'level-1',
  section: 'A',
  homeroom_teacher_id: null,
  homeroom_teacher: null,
  max_capacity: 30,
  grading_regime: 'quantitative_1_20',
  school_year: null,
  academic_level: {
    id: 'level-1',
    level_number: 3,
    name: '3.er Año',
    stage: 'high_school',
    grading_regime: 'quantitative_1_20',
  },
};

const annual = (
  id: string,
  via_homeroom_view: boolean,
  overrides: Partial<AnnualResultResponse> = {},
): AnnualResultResponse => ({
  id,
  enrollment_id: 'enr-1',
  course_subject_id: 'cs-1',
  status: 'passed',
  regular_grade: null,
  final_grade: null,
  final_letter: 'B',
  remediation_grade: null,
  remediation_date: null,
  remediation_notes: null,
  calculated_at: '2026-11-15T00:00:00Z',
  closed_at: '2026-11-15T00:00:00Z',
  closed_by_employee_id: null,
  student: {
    id: 'student-1',
    student_code: 'EST-1',
    first_names: 'Ana',
    last_names: 'Pérez',
  },
  subject_name: 'Matemática',
  grading_regime: 'qualitative_primary',
  course: {
    id: 'course-1',
    section: 'A',
    school_year_id: 'year-1',
    academic_level_id: 'level-1',
    academic_level_name: '3.er Año',
    school_year_name: 'Año Escolar 2026-2027',
  },
  via_homeroom_view,
  ...overrides,
});

const page = (
  items: AnnualResultResponse[],
  current = 1,
  total = 1,
): GradingPage<AnnualResultResponse> => ({
  items,
  page: current,
  page_size: 20,
  total_pages: total,
  total_items: items.length,
  via_homeroom_view: false,
});

describe('AnnualResultsListComponent', () => {
  let fixture: ComponentFixture<AnnualResultsListComponent>;
  let http: HttpTestingController;

  beforeAll(() => {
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

  async function createComponent(): Promise<void> {
    await TestBed.configureTestingModule({
      imports: [AnnualResultsListComponent],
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
    fixture = TestBed.createComponent(AnnualResultsListComponent);
    http = TestBed.inject(HttpTestingController);
    fixture.detectChanges();
    http
      .expectOne(`${environment.apiBaseUrl}/courses?page=1`)
      .flush({
        items: [course],
        page: 1,
        page_size: 100,
        total_pages: 1,
        total_items: 1,
      });
  }

  async function selectContext(): Promise<void> {
    const component = fixture.componentInstance as AnnualResultsListComponent;
    component['filterForm'].controls.course_id.setValue('course-1');
    http
      .expectOne(`${environment.apiBaseUrl}/courses/course-1/subjects?page=1`)
      .flush({
        items: [],
        page: 1,
        page_size: 100,
        total_pages: 0,
        total_items: 0,
      });
    component['filterForm'].controls.course_subject_id.setValue('cs-1');
  }

  afterEach(() => http.verify());

  it('does not request annual results until a course subject is selected', async () => {
    await createComponent();
    http.expectNone(`${environment.apiBaseUrl}/course-subjects/cs-1/annual-results`);
    fixture.detectChanges();
    expect(
      fixture.debugElement.query(By.css('[data-testid="select-context"]')),
    ).not.toBeNull();
  });

  it('renders one card per annual result with student name, code and subject', async () => {
    await createComponent();
    await selectContext();
    http
      .expectOne(
        `${environment.apiBaseUrl}/course-subjects/cs-1/annual-results?page=1&page_size=20`,
      )
      .flush(page([annual('annual-1', false)]));
    fixture.detectChanges();

    const cards = fixture.debugElement.queryAll(
      By.css('a[href*="/grading/annual-results/"]'),
    );
    expect(cards.length).toBe(1);
    expect(cards[0].nativeElement.textContent).toContain('Pérez, Ana');
    expect(cards[0].nativeElement.textContent).toContain('EST-1');
    expect(cards[0].nativeElement.textContent).toContain('Matemática');
    expect(cards[0].nativeElement.textContent).toContain('B');
  });

  it('shows the homeroom-view badge for a guide', async () => {
    await createComponent();
    await selectContext();
    http
      .expectOne(
        `${environment.apiBaseUrl}/course-subjects/cs-1/annual-results?page=1&page_size=20`,
      )
      .flush(page([annual('annual-1', true)]));
    fixture.detectChanges();
    expect(
      fixture.debugElement.queryAll(By.css('[data-testid="homeroom-badge"]')).length,
    ).toBe(1);
  });

  it('closes the year and reloads the list', async () => {
    await createComponent();
    await selectContext();
    http
      .expectOne(
        `${environment.apiBaseUrl}/course-subjects/cs-1/annual-results?page=1&page_size=20`,
      )
      .flush(page([]));
    fixture.detectChanges();

    fixture.debugElement
      .query(By.css('[data-testid="calculate-annual"]'))
      .nativeElement.click();
    fixture.detectChanges();
    fixture.debugElement
      .query(By.css('[data-testid="confirm-neutral"]'))
      .nativeElement.click();
    const request = http.expectOne(
      `${environment.apiBaseUrl}/course-subjects/cs-1/annual-result/calculate`,
    );
    expect(request.request.method).toBe('POST');
    request.flush({ calculated: 1, skipped: 0 });
    http
      .expectOne(
        `${environment.apiBaseUrl}/course-subjects/cs-1/annual-results?page=1&page_size=20`,
      )
      .flush(page([annual('annual-1', false)]));
    fixture.detectChanges();

    expect(
      fixture.debugElement.query(By.css('[data-testid="calculate-success"]')).nativeElement
        .textContent,
    ).toContain('Cierre anual completado');
  });

  it('warns that existing annual results will be recalculated for preschool and primary', async () => {
    await createComponent();
    await selectContext();
    http
      .expectOne(
        `${environment.apiBaseUrl}/course-subjects/cs-1/annual-results?page=1&page_size=20`,
      )
      .flush(page([annual('annual-1', false)]));
    fixture.detectChanges();

    fixture.debugElement
      .query(By.css('[data-testid="calculate-annual"]'))
      .nativeElement.click();
    fixture.detectChanges();

    const content = fixture.nativeElement.textContent as string;
    expect(content).toContain('se recalcularán');
    expect(content).toContain('Preescolar y Primaria');
    expect(content).not.toContain('reparaciones');
  });

  it('never shows remediation data in the annual result cards', async () => {
    await createComponent();
    await selectContext();
    http
      .expectOne(
        `${environment.apiBaseUrl}/course-subjects/cs-1/annual-results?page=1&page_size=20`,
      )
      .flush(
        page([
          annual('annual-1', false, {
            remediation_grade: '12.50',
            remediation_date: '2026-12-01',
          }),
        ]),
      );
    fixture.detectChanges();

    const card = fixture.debugElement.query(By.css('a[href*="/grading/annual-results/"]'));
    const text = card.nativeElement.textContent as string;
    expect(text).toContain('Cerrado');
    expect(text).not.toContain('Reparación');
  });

  it('persiste el contexto de los filtros en query params', async () => {
    await createComponent();
    const navigate = vi.spyOn(TestBed.inject(Router), 'navigate').mockResolvedValue(true);
    await selectContext();
    http
      .expectOne(`${environment.apiBaseUrl}/course-subjects/cs-1/annual-results?page=1&page_size=20`)
      .flush(page([]));

    const queryParams = (
      navigate.mock.calls.at(-1)?.[1] as { queryParams?: Record<string, string | null> } | undefined
    )?.queryParams;
    expect(queryParams?.['course_id']).toBe('course-1');
    expect(queryParams?.['course_subject_id']).toBe('cs-1');
  });
});
