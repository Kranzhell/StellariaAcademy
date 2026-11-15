import { ComponentFixture, TestBed } from '@angular/core/testing';
import { provideHttpClient, withInterceptors } from '@angular/common/http';
import { HttpTestingController, provideHttpClientTesting } from '@angular/common/http/testing';
import { ActivatedRoute, convertToParamMap, provideRouter } from '@angular/router';
import { By } from '@angular/platform-browser';

import { baseUrlInterceptor } from '@core/http/base-url.interceptor';
import { GradeResponse, GradingPage } from '@features/grading/grading.types';
import { environment } from '@env/environment';

import { GradeDetailComponent } from './grade-detail.component';

const grade: GradeResponse = {
  id: '00000000-0000-0000-0000-000000000001',
  enrollment_id: '00000000-0000-0000-0000-000000000010',
  course_subject_id: '00000000-0000-0000-0000-000000000020',
  evaluation_id: '00000000-0000-0000-0000-000000000030',
  graded_by_employee_id: null,
  quantitative_grade: '15.50',
  qualitative_ebra: 'B',
  descriptive_progress: null,
  observation: 'Buen desempeño',
  graded_at: '2026-08-12T00:00:00Z',
  voided_at: null,
  voided_by_employee_id: null,
  void_reason: null,
  supersedes_grade_id: null,
  evaluation: {
    id: '00000000-0000-0000-0000-000000000030',
    title: 'Examen 1',
    evaluation_number: 1,
    term_id: '00000000-0000-0000-0000-000000000040',
    status: 'published',
  },
  via_homeroom_view: false,
};

const queryParams = {
  course_subject_id: grade.course_subject_id,
  evaluation_id: grade.evaluation_id,
  enrollment_id: grade.enrollment_id,
};

const gradesUrl = `${environment.apiBaseUrl}/course-subjects/${grade.course_subject_id}/grades?evaluation_id=${grade.evaluation_id}&enrollment_id=${grade.enrollment_id}&include_voided=true&page=1&page_size=50`;

const page = (items: GradeResponse[]): GradingPage<GradeResponse> => ({
  items,
  page: 1,
  page_size: 50,
  total_pages: 1,
  total_items: items.length,
  via_homeroom_view: false,
});

describe('GradeDetailComponent', () => {
  let fixture: ComponentFixture<GradeDetailComponent>;
  let http: HttpTestingController;

  beforeEach(() => {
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

  async function createComponent(
    id: string,
    params: Record<string, string> = queryParams,
  ): Promise<void> {
    await TestBed.configureTestingModule({
      imports: [GradeDetailComponent],
      providers: [
        provideHttpClient(withInterceptors([baseUrlInterceptor])),
        provideHttpClientTesting(),
        provideRouter([]),
        {
          provide: ActivatedRoute,
          useValue: { snapshot: { queryParamMap: convertToParamMap(params) } },
        },
      ],
    }).compileComponents();
    fixture = TestBed.createComponent(GradeDetailComponent);
    fixture.componentRef.setInput('id', id);
    http = TestBed.inject(HttpTestingController);
    fixture.detectChanges();
  }

  afterEach(() => http.verify());

  it('loads the grade from the course-subject list and shows the evaluation title', async () => {
    await createComponent(grade.id);
    const req = http.expectOne(gradesUrl);
    expect(req.request.method).toBe('GET');
    req.flush(page([grade]));
    fixture.detectChanges();

    expect(fixture.debugElement.query(By.css('h1')).nativeElement.textContent).toContain('Examen 1');
  });

  it('shows the homeroom-view badge when the list is homeroom-only', async () => {
    await createComponent(grade.id);
    http.expectOne(gradesUrl).flush({ ...page([grade]), via_homeroom_view: true });
    fixture.detectChanges();

    const badges = fixture.debugElement.queryAll(By.css('[data-testid="homeroom-badge"]'));
    expect(badges.length).toBeGreaterThanOrEqual(1);
    expect(badges[0].nativeElement.textContent).toContain('Vista como docente-guía');
  });

  it('hides the homeroom-view badge when the list is not homeroom-only', async () => {
    await createComponent(grade.id);
    http.expectOne(gradesUrl).flush(page([grade]));
    fixture.detectChanges();

    expect(fixture.debugElement.query(By.css('[data-testid="homeroom-badge"]'))).toBeNull();
  });

  it('shows a not-found state when the grade is not in the list', async () => {
    await createComponent('00000000-0000-0000-0000-000000000999');
    http.expectOne(gradesUrl).flush(page([]));
    fixture.detectChanges();

    expect(fixture.debugElement.query(By.css('[data-testid="not-found"]'))).not.toBeNull();
  });

  it('shows a not-found state when the route lacks context params', async () => {
    await createComponent(grade.id, {});
    fixture.detectChanges();

    expect(fixture.debugElement.query(By.css('[data-testid="not-found"]'))).not.toBeNull();
  });
});
