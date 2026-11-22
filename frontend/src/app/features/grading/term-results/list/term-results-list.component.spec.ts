import { ComponentFixture, TestBed } from '@angular/core/testing';
import { provideHttpClient, withInterceptors } from '@angular/common/http';
import { HttpTestingController, provideHttpClientTesting } from '@angular/common/http/testing';
import { provideRouter, Router } from '@angular/router';
import { By } from '@angular/platform-browser';
import { vi } from 'vitest';

import { SessionService } from '@core/session/session.service';
import { baseUrlInterceptor } from '@core/http/base-url.interceptor';
import { CourseResponse } from '@features/enrollment/enrollment.types';
import { GradingPage, TermResultResponse } from '@features/grading/grading.types';
import { environment } from '@env/environment';

import { TermResultsListComponent } from './term-results-list.component';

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

const termResult = (id: string, via_homeroom_view: boolean): TermResultResponse => ({
  id,
  enrollment_id: 'enrollment-10',
  course_subject_id: 'cs-1',
  term_id: 'term-1',
  quantitative_final: '17.00',
  qualitative_ebra: null,
  descriptive_summary: null,
  calculated_at: '2026-08-12T00:00:00Z',
  closed_at: null,
  closed_by_employee_id: null,
  term: { id: 'term-1', term_number: 1, name: 'Primer lapso' },
  student: {
    id: 'student-1',
    student_code: 'EST-1',
    first_names: 'Ana',
    last_names: 'Pérez',
  },
  subject_name: 'Matemática',
  grading_regime: 'quantitative_1_20',
  course: {
    id: 'course-1',
    section: 'A',
    school_year_id: 'year-1',
    academic_level_id: 'level-1',
    academic_level_name: '3.er Año',
    school_year_name: 'Año Escolar 2026-2027',
  },
  via_homeroom_view,
});

const page = (
  items: TermResultResponse[],
  current = 1,
  total = 1,
): GradingPage<TermResultResponse> => ({
  items,
  page: current,
  page_size: 20,
  total_pages: total,
  total_items: items.length,
  via_homeroom_view: false,
});

describe('TermResultsListComponent', () => {
  let fixture: ComponentFixture<TermResultsListComponent>;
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
      imports: [TermResultsListComponent],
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
    fixture = TestBed.createComponent(TermResultsListComponent);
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
    const component = fixture.componentInstance as TermResultsListComponent;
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
    http
      .expectOne(`${environment.apiBaseUrl}/school-years/year-1/terms`)
      .flush([{ id: 'term-1', term_number: 1, name: 'Primer Lapso', is_open: true }]);
    component['filterForm'].controls.course_subject_id.setValue('cs-1');
  }

  afterEach(() => http.verify());

  it('does not request term results until a course subject is selected', async () => {
    await createComponent();
    http.expectNone(`${environment.apiBaseUrl}/course-subjects/cs-1/term-results`);
    fixture.detectChanges();
    expect(fixture.debugElement.query(By.css('[data-testid="select-context"]'))).not.toBeNull();
  });

  it('renders one card per term result with student and term label', async () => {
    await createComponent();
    await selectContext();
    http
      .expectOne(`${environment.apiBaseUrl}/course-subjects/cs-1/term-results?page=1&page_size=20`)
      .flush(page([termResult('result-1', false)]));
    fixture.detectChanges();

    const cards = fixture.debugElement.queryAll(By.css('a[href*="/grading/term-results/"]'));
    expect(cards.length).toBe(1);
    expect(cards[0].nativeElement.textContent).toContain('Pérez, Ana');
    expect(cards[0].nativeElement.textContent).toContain('EST-1');
    expect(cards[0].nativeElement.textContent).toContain('Primer lapso');
    expect(cards[0].nativeElement.textContent).toContain('Matemática');
  });

  it('shows the homeroom-view badge when result.via_homeroom_view is true', async () => {
    await createComponent();
    await selectContext();
    http
      .expectOne(`${environment.apiBaseUrl}/course-subjects/cs-1/term-results?page=1&page_size=20`)
      .flush(page([termResult('result-1', true)]));
    fixture.detectChanges();
    expect(fixture.debugElement.queryAll(By.css('[data-testid="homeroom-badge"]')).length).toBe(1);
  });

  it('shows a Load more button while more pages remain', async () => {
    await createComponent();
    await selectContext();
    http
      .expectOne(`${environment.apiBaseUrl}/course-subjects/cs-1/term-results?page=1&page_size=20`)
      .flush(page([termResult('result-1', false)], 1, 2));
    fixture.detectChanges();
    expect(fixture.debugElement.query(By.css('[data-testid="load-more"]'))).not.toBeNull();
  });

  it('disables closing the term until a term is selected', async () => {
    await createComponent();
    await selectContext();
    http
      .expectOne(`${environment.apiBaseUrl}/course-subjects/cs-1/term-results?page=1&page_size=20`)
      .flush(page([]));
    fixture.detectChanges();

    const button = fixture.debugElement.query(By.css('[data-testid="calculate-term"]'))
      .nativeElement as HTMLButtonElement;
    expect(button.disabled).toBe(true);
  });

  it('closes the term and reloads the results', async () => {
    await createComponent();
    await selectContext();
    http
      .expectOne(`${environment.apiBaseUrl}/course-subjects/cs-1/term-results?page=1&page_size=20`)
      .flush(page([]));
    const component = fixture.componentInstance as TermResultsListComponent;
    component['filterForm'].controls.term_id.setValue('term-1');
    http
      .expectOne(
        `${environment.apiBaseUrl}/course-subjects/cs-1/term-results?term_id=term-1&page=1&page_size=20`,
      )
      .flush(page([]));
    fixture.detectChanges();

    fixture.debugElement.query(By.css('[data-testid="calculate-term"]')).nativeElement.click();
    fixture.detectChanges();
    fixture.debugElement.query(By.css('[data-testid="confirm-neutral"]')).nativeElement.click();
    const request = http.expectOne(
      `${environment.apiBaseUrl}/course-subjects/cs-1/terms/term-1/results/calculate`,
    );
    expect(request.request.method).toBe('POST');
    request.flush({ calculated: 1, skipped: 0 });
    http
      .expectOne(
        `${environment.apiBaseUrl}/course-subjects/cs-1/term-results?term_id=term-1&page=1&page_size=20`,
      )
      .flush(page([termResult('result-1', false)]));
    fixture.detectChanges();

    expect(
      fixture.debugElement.query(By.css('[data-testid="calculate-success"]')).nativeElement
        .textContent,
    ).toContain('Lapso cerrado');
  });

  it('captures a descriptive summary per student before closing a preschool term', async () => {
    await createComponent();
    const component = fixture.componentInstance as TermResultsListComponent;
    component['filterForm'].controls.course_id.setValue('course-1');
    http
      .expectOne(`${environment.apiBaseUrl}/courses/course-1/subjects?page=1`)
      .flush({
        items: [
          {
            id: 'cs-pree',
            course_id: 'course-1',
            subject_id: 'subject-1',
            weekly_hours: 4,
            report_card_order: null,
            grading_regime: 'descriptive',
            subject: { id: 'subject-1', name: 'Expresión Plástica' },
          },
        ],
        page: 1,
        page_size: 100,
        total_pages: 1,
        total_items: 1,
      });
    http
      .expectOne(`${environment.apiBaseUrl}/school-years/year-1/terms`)
      .flush([{ id: 'term-1', term_number: 1, name: 'Primer Lapso', is_open: true }]);
    component['filterForm'].controls.course_subject_id.setValue('cs-pree');
    http
      .expectOne(
        `${environment.apiBaseUrl}/course-subjects/cs-pree/term-results?page=1&page_size=20`,
      )
      .flush(page([]));

    component['filterForm'].controls.term_id.setValue('term-1');
    http
      .expectOne(
        `${environment.apiBaseUrl}/course-subjects/cs-pree/term-results?term_id=term-1&page=1&page_size=20`,
      )
      .flush(page([]));
    fixture.detectChanges();

    fixture.debugElement.query(By.css('[data-testid="calculate-term"]')).nativeElement.click();
    fixture.detectChanges();
    http
      .expectOne(
        `${environment.apiBaseUrl}/course-subjects/cs-pree/term-results?term_id=term-1&page=1`,
      )
      .flush(page([]));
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
            student: {
              id: 'student-1',
              student_code: 'EST-1',
              first_names: 'Ana',
              last_names: 'Pérez',
            },
            course: null,
          },
        ],
        page: 1,
        page_size: 100,
        total_pages: 1,
        total_items: 1,
      });
    fixture.detectChanges();

    expect(fixture.nativeElement.textContent).toContain('Pérez, Ana · EST-1');
    const submit = fixture.debugElement.query(By.css('[data-testid="descriptive-submit"]'))
      .nativeElement as HTMLButtonElement;
    expect(submit.disabled).toBe(true);

    component['descriptiveRows']()[0].control.setValue('Consolidó los procesos del lapso.');
    fixture.detectChanges();
    expect(component['canSubmitDescriptive']()).toBe(true);
    const enabled = fixture.debugElement.query(
      By.css('[data-testid="descriptive-submit"]'),
    ).nativeElement as HTMLButtonElement;
    expect(enabled.disabled).toBe(false);

    component['submitDescriptive']();
    const request = http.expectOne(
      `${environment.apiBaseUrl}/course-subjects/cs-pree/terms/term-1/results/calculate`,
    );
    expect(request.request.method).toBe('POST');
    expect(request.request.body).toEqual({
      results: [
        { enrollment_id: 'enr-1', descriptive_summary: 'Consolidó los procesos del lapso.' },
      ],
    });
    request.flush({ calculated: 1, skipped: 0 });
    http
      .expectOne(
        `${environment.apiBaseUrl}/course-subjects/cs-pree/term-results?term_id=term-1&page=1&page_size=20`,
      )
      .flush(page([]));
    fixture.detectChanges();

    expect(fixture.nativeElement.textContent).toContain('Lapso cerrado: 1 estudiante(s)');
  });

  it('persiste el contexto de los filtros en query params', async () => {
    await createComponent();
    const navigate = vi.spyOn(TestBed.inject(Router), 'navigate').mockResolvedValue(true);
    await selectContext();
    http
      .expectOne(`${environment.apiBaseUrl}/course-subjects/cs-1/term-results?page=1&page_size=20`)
      .flush(page([]));

    const queryParams = (
      navigate.mock.calls.at(-1)?.[1] as { queryParams?: Record<string, string | null> } | undefined
    )?.queryParams;
    expect(queryParams?.['course_id']).toBe('course-1');
    expect(queryParams?.['course_subject_id']).toBe('cs-1');
  });
});
