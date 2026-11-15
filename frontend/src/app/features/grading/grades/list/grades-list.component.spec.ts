import { ComponentFixture, TestBed } from '@angular/core/testing';
import { provideHttpClient, withInterceptors } from '@angular/common/http';
import { HttpTestingController, provideHttpClientTesting } from '@angular/common/http/testing';
import { provideRouter } from '@angular/router';
import { By } from '@angular/platform-browser';

import { SessionService } from '@core/session/session.service';
import { baseUrlInterceptor } from '@core/http/base-url.interceptor';
import { CourseResponse } from '@features/enrollment/enrollment.types';
import { GradeResponse, GradingPage } from '@features/grading/grading.types';
import { environment } from '@env/environment';

import { GradesListComponent } from './grades-list.component';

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

const grade = (id: string, via_homeroom_view: boolean): GradeResponse => ({
  id,
  enrollment_id: 'enrollment-10',
  course_subject_id: 'cs-1',
  evaluation_id: 'eval-30',
  graded_by_employee_id: null,
  quantitative_grade: '15.50',
  qualitative_ebra: 'B',
  descriptive_progress: null,
  observation: null,
  graded_at: '2026-08-12T00:00:00Z',
  voided_at: null,
  voided_by_employee_id: null,
  void_reason: null,
  supersedes_grade_id: null,
  evaluation: {
    id: 'eval-30',
    title: 'Examen 1',
    evaluation_number: 1,
    term_id: 'term-1',
    status: 'published',
  },
  term: { id: 'term-1', term_number: 1, name: 'Primer Lapso' },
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

const page = (items: GradeResponse[], current = 1, total = 1): GradingPage<GradeResponse> => ({
  items,
  page: current,
  page_size: 20,
  total_pages: total,
  total_items: items.length,
  via_homeroom_view: false,
});

describe('GradesListComponent', () => {
  let fixture: ComponentFixture<GradesListComponent>;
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
      imports: [GradesListComponent],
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
    fixture = TestBed.createComponent(GradesListComponent);
    http = TestBed.inject(HttpTestingController);
    fixture.detectChanges();
    http
      .expectOne(`${environment.apiBaseUrl}/school-years?page=1&page_size=50`)
      .flush({ items: [], page: 1, page_size: 50, total_pages: 0, total_items: 0 });
    http
      .expectOne(`${environment.apiBaseUrl}/courses?page=1&page_size=100`)
      .flush({
        items: [course],
        page: 1,
        page_size: 100,
        total_pages: 1,
        total_items: 1,
      });
  }

  async function selectContext(): Promise<void> {
    const component = fixture.componentInstance as GradesListComponent;
    component['filterForm'].controls.course_id.setValue('course-1');
    http
      .expectOne(`${environment.apiBaseUrl}/courses/course-1/subjects?page=1&page_size=100`)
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

  it('does not request grades until a course subject is selected', async () => {
    await createComponent();
    http.expectNone(`${environment.apiBaseUrl}/course-subjects/cs-1/grades`);
    fixture.detectChanges();
    expect(fixture.debugElement.query(By.css('[data-testid="select-context"]'))).not.toBeNull();
  });

  it('renders one card per grade with link, student and evaluation title', async () => {
    await createComponent();
    await selectContext();
    http
      .expectOne(`${environment.apiBaseUrl}/course-subjects/cs-1/grades?page=1&page_size=20`)
      .flush(page([grade('grade-1', false)]));
    fixture.detectChanges();

    const cards = fixture.debugElement.queryAll(By.css('a[href*="/grading/grades/"]'));
    expect(cards.length).toBe(1);
    expect(cards[0].nativeElement.textContent).toContain('Pérez, Ana');
    expect(cards[0].nativeElement.textContent).toContain('EST-1');
    expect(cards[0].nativeElement.textContent).toContain('Examen 1');
    expect(cards[0].nativeElement.textContent).toContain('Matemática');
  });

  it('shows the homeroom-view badge when grade.via_homeroom_view is true', async () => {
    await createComponent();
    await selectContext();
    http
      .expectOne(`${environment.apiBaseUrl}/course-subjects/cs-1/grades?page=1&page_size=20`)
      .flush(page([grade('grade-1', true)]));
    fixture.detectChanges();
    expect(fixture.debugElement.queryAll(By.css('[data-testid="homeroom-badge"]')).length).toBe(1);
  });

  it('hides the homeroom-view badge when grade.via_homeroom_view is false', async () => {
    await createComponent();
    await selectContext();
    http
      .expectOne(`${environment.apiBaseUrl}/course-subjects/cs-1/grades?page=1&page_size=20`)
      .flush(page([grade('grade-1', false)]));
    fixture.detectChanges();
    expect(fixture.debugElement.queryAll(By.css('[data-testid="homeroom-badge"]')).length).toBe(0);
  });

  it('shows a Load more button while more pages remain', async () => {
    await createComponent();
    await selectContext();
    http
      .expectOne(`${environment.apiBaseUrl}/course-subjects/cs-1/grades?page=1&page_size=20`)
      .flush(page([grade('grade-1', false)], 1, 2));
    fixture.detectChanges();
    expect(fixture.debugElement.query(By.css('[data-testid="load-more"]'))).not.toBeNull();
  });

  describe('create grade modal', () => {
    it('opens the dialog when the create button is clicked', async () => {
      await createComponent();
      fixture.debugElement.query(By.css('[data-testid="open-create"]')).nativeElement.click();
      fixture.detectChanges();
      expect(fixture.debugElement.query(By.css('dialog[open]'))).not.toBeNull();
      expect(
        fixture.debugElement.query(By.css('[data-testid="wizard-next"]')),
      ).not.toBeNull();
    });

    it('blocks advancement at step 0 when required fields are empty', async () => {
      await createComponent();
      fixture.debugElement.query(By.css('[data-testid="open-create"]')).nativeElement.click();
      fixture.detectChanges();

      fixture.debugElement.query(By.css('[data-testid="wizard-next"]')).nativeElement.click();
      fixture.detectChanges();

      const component = fixture.componentInstance as GradesListComponent;
      expect(component['currentStep']()).toBe(0);
      expect(component['createForm'].controls.school_year_id.touched).toBe(true);
    });

    it('shows only the regime control and requests published evaluations', async () => {
      await createComponent();
      fixture.debugElement.query(By.css('[data-testid="open-create"]')).nativeElement.click();
      fixture.detectChanges();
      const component = fixture.componentInstance as GradesListComponent;

      component['createForm'].controls.course_id.setValue('course-1');
      http
        .expectOne(`${environment.apiBaseUrl}/courses/course-1/subjects?page=1&page_size=100`)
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
        .expectOne(`${environment.apiBaseUrl}/enrollments?course_id=course-1&page=1&page_size=100`)
        .flush({ items: [], page: 1, page_size: 100, total_pages: 0, total_items: 0 });

      component['createForm'].controls.course_subject_id.setValue('cs-pree');
      http
        .expectOne(
          `${environment.apiBaseUrl}/course-subjects/cs-pree/evaluations?status=published&page=1&page_size=50`,
        )
        .flush({ items: [], page: 1, page_size: 50, total_pages: 0, total_items: 0 });
      fixture.detectChanges();

      expect(fixture.debugElement.query(By.css('#grade-descriptive'))).not.toBeNull();
      expect(fixture.debugElement.query(By.css('#grade-quantitative'))).toBeNull();
      expect(fixture.debugElement.query(By.css('#grade-qualitative'))).toBeNull();
    });
  });
});
