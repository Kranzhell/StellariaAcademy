import { ComponentFixture, TestBed } from '@angular/core/testing';
import { provideHttpClient, withInterceptors } from '@angular/common/http';
import { HttpTestingController, provideHttpClientTesting } from '@angular/common/http/testing';
import { provideRouter } from '@angular/router';
import { By } from '@angular/platform-browser';

import { baseUrlInterceptor } from '@core/http/base-url.interceptor';
import { EvaluationResponse, Page } from '@features/grading/grading.types';
import { environment } from '@env/environment';

import { EvaluationsListComponent } from './evaluations-list.component';

const evaluation = (id: string, title: string): EvaluationResponse => ({
  id,
  course_subject_id: '00000000-0000-0000-0000-000000000001',
  term_id: '00000000-0000-0000-0000-000000000002',
  teacher_assignment_id: null,
  evaluation_number: 1,
  title,
  description: null,
  status: 'draft',
  weight_percentage: '30.00',
  due_on: null,
  published_at: null,
  closed_at: null,
  created_at: '2026-08-12T00:00:00Z',
  updated_at: '2026-08-12T00:00:00Z',
  course_subject: null,
  term: null,
});

const emptyPage: Page<EvaluationResponse> = { items: [], next_cursor: null };

describe('EvaluationsListComponent', () => {
  let fixture: ComponentFixture<EvaluationsListComponent>;
  let http: HttpTestingController;
  let initialRequest: import('@angular/common/http/testing').TestRequest;

  async function createComponent(): Promise<void> {
    await TestBed.configureTestingModule({
      imports: [EvaluationsListComponent],
      providers: [
        provideHttpClient(withInterceptors([baseUrlInterceptor])),
        provideHttpClientTesting(),
        provideRouter([]),
      ],
    }).compileComponents();
    fixture = TestBed.createComponent(EvaluationsListComponent);
    http = TestBed.inject(HttpTestingController);
    fixture.detectChanges();
    initialRequest = http.expectOne(`${environment.apiBaseUrl}/evaluations`);
  }

  afterEach(() => http.verify());

  it('fetches the first page on init without query params', async () => {
    await createComponent();
    expect(initialRequest.request.method).toBe('GET');
    expect(initialRequest.request.params.has('cursor')).toBe(false);
    initialRequest.flush(emptyPage);
  });

  it('shows an empty state when no evaluations are returned', async () => {
    await createComponent();
    initialRequest.flush(emptyPage);
    fixture.detectChanges();
    const empty = fixture.debugElement.query(By.css('[data-testid="empty"]'));
    expect(empty).not.toBeNull();
  });

  it('renders one card per evaluation with link to the detail', async () => {
    await createComponent();
    initialRequest.flush({
      items: [evaluation('00000000-0000-0000-0000-000000000001', 'Examen 1')],
      next_cursor: null,
    });
    fixture.detectChanges();
    const cards = fixture.debugElement.queryAll(By.css('a[href*="/grading/evaluations/"]'));
    expect(cards.length).toBe(1);
    expect(cards[0].nativeElement.textContent).toContain('Examen 1');
  });

  it('shows a Load more button when next_cursor is non-null', async () => {
    await createComponent();
    initialRequest.flush({
      items: [evaluation('00000000-0000-0000-0000-000000000001', 'Examen 1')],
      next_cursor: 'opaque-token',
    });
    fixture.detectChanges();
    expect(fixture.debugElement.query(By.css('[data-testid="load-more"]'))).not.toBeNull();
  });

  it('hides the Load more button when next_cursor is null', async () => {
    await createComponent();
    initialRequest.flush({
      items: [evaluation('00000000-0000-0000-0000-000000000001', 'Examen 1')],
      next_cursor: null,
    });
    fixture.detectChanges();
    expect(fixture.debugElement.query(By.css('[data-testid="load-more"]'))).toBeNull();
  });
});
