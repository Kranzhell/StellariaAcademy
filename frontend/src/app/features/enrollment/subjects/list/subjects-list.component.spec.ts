import { ComponentFixture, TestBed } from '@angular/core/testing';
import { provideHttpClient, withInterceptors } from '@angular/common/http';
import { HttpTestingController, provideHttpClientTesting } from '@angular/common/http/testing';
import { provideRouter } from '@angular/router';
import { By } from '@angular/platform-browser';

import { baseUrlInterceptor } from '@core/http/base-url.interceptor';
import { Page, SubjectResponse } from '@features/enrollment/enrollment.types';
import { environment } from '@env/environment';

import { SubjectsListComponent } from './subjects-list.component';

const subject = (id: string): SubjectResponse => ({
  id,
  code: `MAT-${id.slice(-3)}`,
  name: 'Matemáticas',
  is_specialty: false,
  report_card_order: 1,
  default_grading_scale: 'quantitative_1_20',
  created_at: '2026-08-12T00:00:00Z',
  updated_at: '2026-08-12T00:00:00Z',
});

const emptyPage: Page<SubjectResponse> = { items: [], next_cursor: null };

describe('SubjectsListComponent', () => {
  let fixture: ComponentFixture<SubjectsListComponent>;
  let http: HttpTestingController;

  async function createComponent(): Promise<void> {
    await TestBed.configureTestingModule({
      imports: [SubjectsListComponent],
      providers: [
        provideHttpClient(withInterceptors([baseUrlInterceptor])),
        provideHttpClientTesting(),
        provideRouter([]),
      ],
    }).compileComponents();
    fixture = TestBed.createComponent(SubjectsListComponent);
    http = TestBed.inject(HttpTestingController);
    fixture.detectChanges();
  }

  afterEach(() => http.verify());

  it('fetches the first page on init without query params', async () => {
    await createComponent();
    const req = http.expectOne(`${environment.apiBaseUrl}/subjects`);
    expect(req.request.method).toBe('GET');
    req.flush(emptyPage);
  });

  it('shows an empty state when no subjects are returned', async () => {
    await createComponent();
    http.expectOne(`${environment.apiBaseUrl}/subjects`).flush(emptyPage);
    fixture.detectChanges();
    expect(fixture.debugElement.query(By.css('[data-testid="empty"]'))).not.toBeNull();
  });

  it('renders one card per subject with link to the detail', async () => {
    await createComponent();
    http.expectOne(`${environment.apiBaseUrl}/subjects`).flush({
      items: [subject('00000000-0000-0000-0000-000000000001')],
      next_cursor: null,
    });
    fixture.detectChanges();
    const cards = fixture.debugElement.queryAll(By.css('a[href*="/enrollment/subjects/"]'));
    expect(cards.length).toBe(1);
    expect(cards[0].nativeElement.textContent).toContain('Matemáticas');
  });

  it('shows a Load more button when next_cursor is non-null', async () => {
    await createComponent();
    http.expectOne(`${environment.apiBaseUrl}/subjects`).flush({
      items: [subject('00000000-0000-0000-0000-000000000001')],
      next_cursor: 'opaque-token',
    });
    fixture.detectChanges();
    expect(fixture.debugElement.query(By.css('[data-testid="load-more"]'))).not.toBeNull();
  });
});