import { ComponentFixture, TestBed } from '@angular/core/testing';
import { provideHttpClient, withInterceptors } from '@angular/common/http';
import { HttpTestingController, provideHttpClientTesting } from '@angular/common/http/testing';
import { ActivatedRoute, convertToParamMap, provideRouter } from '@angular/router';
import { By } from '@angular/platform-browser';

import { baseUrlInterceptor } from '@core/http/base-url.interceptor';
import { GradingPage, TermResultResponse } from '@features/grading/grading.types';
import { environment } from '@env/environment';

import { TermResultDetailComponent } from './term-result-detail.component';

const result: TermResultResponse = {
  id: '00000000-0000-0000-0000-000000000001',
  enrollment_id: '00000000-0000-0000-0000-000000000010',
  course_subject_id: '00000000-0000-0000-0000-000000000020',
  term_id: '00000000-0000-0000-0000-000000000040',
  quantitative_final: '17.00',
  qualitative_ebra: null,
  descriptive_summary: null,
  calculated_at: '2026-08-12T00:00:00Z',
  closed_at: null,
  closed_by_employee_id: null,
  term: { id: '00000000-0000-0000-0000-000000000040', term_number: 1, name: 'Primer lapso' },
  via_homeroom_view: false,
};

const queryParams = {
  course_subject_id: result.course_subject_id,
  term_id: result.term_id,
  enrollment_id: result.enrollment_id,
};

const resultsUrl = `${environment.apiBaseUrl}/course-subjects/${result.course_subject_id}/term-results?term_id=${result.term_id}&page=1&page_size=50`;

const page = (items: TermResultResponse[]): GradingPage<TermResultResponse> => ({
  items,
  page: 1,
  page_size: 50,
  total_pages: 1,
  total_items: items.length,
  via_homeroom_view: false,
});

describe('TermResultDetailComponent', () => {
  let fixture: ComponentFixture<TermResultDetailComponent>;
  let http: HttpTestingController;

  async function createComponent(
    id: string,
    params: Record<string, string> = queryParams,
  ): Promise<void> {
    await TestBed.configureTestingModule({
      imports: [TermResultDetailComponent],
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
    fixture = TestBed.createComponent(TermResultDetailComponent);
    fixture.componentRef.setInput('id', id);
    http = TestBed.inject(HttpTestingController);
    fixture.detectChanges();
  }

  afterEach(() => http.verify());

  it('loads the term result from the course-subject list and shows the term label', async () => {
    await createComponent(result.id);
    const req = http.expectOne(resultsUrl);
    expect(req.request.method).toBe('GET');
    req.flush(page([result]));
    fixture.detectChanges();

    expect(fixture.debugElement.query(By.css('h1')).nativeElement.textContent).toContain('Primer lapso');
  });

  it('shows the homeroom-view badge when the list is homeroom-only', async () => {
    await createComponent(result.id);
    http.expectOne(resultsUrl).flush({ ...page([result]), via_homeroom_view: true });
    fixture.detectChanges();

    expect(
      fixture.debugElement.query(By.css('[data-testid="homeroom-badge"]')).nativeElement.textContent,
    ).toContain('Vista como docente-guía');
  });

  it('hides the homeroom-view badge when the list is not homeroom-only', async () => {
    await createComponent(result.id);
    http.expectOne(resultsUrl).flush(page([result]));
    fixture.detectChanges();

    expect(fixture.debugElement.query(By.css('[data-testid="homeroom-badge"]'))).toBeNull();
  });

  it('shows a not-found state when the term result is not in the list', async () => {
    await createComponent('00000000-0000-0000-0000-000000000999');
    http.expectOne(resultsUrl).flush(page([]));
    fixture.detectChanges();

    expect(fixture.debugElement.query(By.css('[data-testid="not-found"]'))).not.toBeNull();
  });

  it('shows a not-found state when the route lacks context params', async () => {
    await createComponent(result.id, {});
    fixture.detectChanges();

    expect(fixture.debugElement.query(By.css('[data-testid="not-found"]'))).not.toBeNull();
  });
});
