import { ComponentFixture, TestBed } from '@angular/core/testing';
import { provideHttpClient, withInterceptors } from '@angular/common/http';
import { HttpTestingController, provideHttpClientTesting } from '@angular/common/http/testing';
import { provideRouter } from '@angular/router';
import { By } from '@angular/platform-browser';

import { baseUrlInterceptor } from '@core/http/base-url.interceptor';
import { Page, TermResultResponse } from '@features/grading/grading.types';
import { environment } from '@env/environment';

import { TermResultsListComponent } from './term-results-list.component';

const termResult = (id: string, via_homeroom_view: boolean): TermResultResponse => ({
  id,
  enrollment_id: '00000000-0000-0000-0000-000000000010',
  course_subject_id: '00000000-0000-0000-0000-000000000020',
  term_id: '00000000-0000-0000-0000-000000000040',
  quantitative_final: '17.00',
  qualitative_final: null,
  calculated_at: '2026-08-12T00:00:00Z',
  closed_at: null,
  closed_by_employee_id: null,
  enrollment: null,
  course_subject: null,
  term: { id: '00000000-0000-0000-0000-000000000040', term_number: 1, name: 'Primer lapso' },
  via_homeroom_view,
});

const emptyPage: Page<TermResultResponse> = { items: [], next_cursor: null };

describe('TermResultsListComponent', () => {
  let fixture: ComponentFixture<TermResultsListComponent>;
  let http: HttpTestingController;
  let initialRequest: import('@angular/common/http/testing').TestRequest;

  async function createComponent(): Promise<void> {
    await TestBed.configureTestingModule({
      imports: [TermResultsListComponent],
      providers: [
        provideHttpClient(withInterceptors([baseUrlInterceptor])),
        provideHttpClientTesting(),
        provideRouter([]),
      ],
    }).compileComponents();
    fixture = TestBed.createComponent(TermResultsListComponent);
    http = TestBed.inject(HttpTestingController);
    fixture.detectChanges();
    initialRequest = http.expectOne(`${environment.apiBaseUrl}/term-results`);
  }

  afterEach(() => http.verify());

  it('fetches the first page on init without query params', async () => {
    await createComponent();
    expect(initialRequest.request.method).toBe('GET');
    initialRequest.flush(emptyPage);
  });

  it('shows an empty state when no term results are returned', async () => {
    await createComponent();
    initialRequest.flush(emptyPage);
    fixture.detectChanges();
    expect(fixture.debugElement.query(By.css('[data-testid="empty"]'))).not.toBeNull();
  });

  it('renders one card per term result with link to the detail', async () => {
    await createComponent();
    initialRequest.flush({
      items: [termResult('00000000-0000-0000-0000-000000000001', false)],
      next_cursor: null,
    });
    fixture.detectChanges();
    const cards = fixture.debugElement.queryAll(By.css('a[href*="/grading/term-results/"]'));
    expect(cards.length).toBe(1);
    expect(cards[0].nativeElement.textContent).toContain('Primer lapso');
  });

  it('shows the homeroom-view badge when result.via_homeroom_view is true', async () => {
    await createComponent();
    initialRequest.flush({
      items: [termResult('00000000-0000-0000-0000-000000000001', true)],
      next_cursor: null,
    });
    fixture.detectChanges();
    const badges = fixture.debugElement.queryAll(By.css('[data-testid="homeroom-badge"]'));
    expect(badges.length).toBe(1);
  });

  it('hides the homeroom-view badge when result.via_homeroom_view is false', async () => {
    await createComponent();
    initialRequest.flush({
      items: [termResult('00000000-0000-0000-0000-000000000001', false)],
      next_cursor: null,
    });
    fixture.detectChanges();
    expect(fixture.debugElement.queryAll(By.css('[data-testid="homeroom-badge"]')).length).toBe(0);
  });
});
