import { ComponentFixture, TestBed } from '@angular/core/testing';
import { provideHttpClient, withInterceptors } from '@angular/common/http';
import { HttpTestingController, provideHttpClientTesting } from '@angular/common/http/testing';
import { provideRouter } from '@angular/router';
import { By } from '@angular/platform-browser';

import { SessionService } from '@core/session/session.service';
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
});

function pageOf(
  items: SubjectResponse[],
  page = 1,
  totalPages = 1,
): Page<SubjectResponse> {
  return {
    items,
    page,
    page_size: 25,
    total_pages: totalPages,
    total_items: items.length,
  };
}

const emptyPage = pageOf([]);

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
    TestBed.inject(SessionService).start({
      token: 'jwt-test',
      username: 'director',
      expires_at: '2030-01-01T00:00:00Z',
      user_id: '00000000-0000-0000-0000-000000000001',
      employee_id: null,
      email: 'director@example.com',
      role: 'director',
    });
    fixture = TestBed.createComponent(SubjectsListComponent);
    http = TestBed.inject(HttpTestingController);
    fixture.detectChanges();
  }

  afterEach(() => http.verify());

  it('fetches the first page on init with page/page_size', async () => {
    await createComponent();
    const req = http.expectOne(`${environment.apiBaseUrl}/subjects?page=1&page_size=25`);
    expect(req.request.method).toBe('GET');
    expect(req.request.params.get('page')).toBe('1');
    expect(req.request.params.get('page_size')).toBe('25');
    req.flush(emptyPage);
  });

  it('shows an empty state when no subjects are returned', async () => {
    await createComponent();
    http.expectOne(`${environment.apiBaseUrl}/subjects?page=1&page_size=25`).flush(emptyPage);
    fixture.detectChanges();
    expect(fixture.debugElement.query(By.css('[data-testid="empty"]'))).not.toBeNull();
  });

  it('renders one card per subject with link to the detail', async () => {
    await createComponent();
    http.expectOne(`${environment.apiBaseUrl}/subjects?page=1&page_size=25`).flush(
      pageOf([subject('00000000-0000-0000-0000-000000000001')]),
    );
    fixture.detectChanges();
    const cards = fixture.debugElement.queryAll(By.css('a[href*="/enrollment/subjects/"]'));
    expect(cards.length).toBe(1);
    expect(cards[0].nativeElement.textContent).toContain('Matemáticas');
  });

  it('shows a Load more button when total_pages is greater than page', async () => {
    await createComponent();
    http.expectOne(`${environment.apiBaseUrl}/subjects?page=1&page_size=25`).flush(
      pageOf([subject('00000000-0000-0000-0000-000000000001')], 1, 2),
    );
    fixture.detectChanges();
    expect(fixture.debugElement.query(By.css('[data-testid="load-more"]'))).not.toBeNull();
  });
});