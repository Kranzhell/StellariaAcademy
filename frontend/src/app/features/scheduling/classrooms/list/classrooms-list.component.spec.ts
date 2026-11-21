import { ComponentFixture, TestBed } from '@angular/core/testing';
import { provideHttpClient, withInterceptors } from '@angular/common/http';
import { HttpTestingController, provideHttpClientTesting } from '@angular/common/http/testing';
import { provideRouter } from '@angular/router';
import { By } from '@angular/platform-browser';

import { SessionService } from '@core/session/session.service';
import { baseUrlInterceptor } from '@core/http/base-url.interceptor';
import { ClassroomResponse, Page } from '@features/scheduling/scheduling.types';
import { environment } from '@env/environment';

import { ClassroomsListComponent } from './classrooms-list.component';

const classroom = (id: string): ClassroomResponse => ({
  id,
  code: `AULA-${id.slice(-3)}`,
  name: 'Aula 101',
  capacity: 30,
  created_at: '2026-08-12T00:00:00Z',
  updated_at: '2026-08-12T00:00:00Z',
});

function pageOf(
  items: ClassroomResponse[],
  page = 1,
  totalPages = 1,
): Page<ClassroomResponse> {
  return {
    items,
    page,
    page_size: 25,
    total_pages: totalPages,
    total_items: items.length,
  };
}

const emptyPage = pageOf([]);
const firstPageUrl = `${environment.apiBaseUrl}/classrooms?page=1&page_size=25`;

describe('ClassroomsListComponent', () => {
  let fixture: ComponentFixture<ClassroomsListComponent>;
  let http: HttpTestingController;

  async function createComponent(): Promise<void> {
    await TestBed.configureTestingModule({
      imports: [ClassroomsListComponent],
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
    fixture = TestBed.createComponent(ClassroomsListComponent);
    http = TestBed.inject(HttpTestingController);
    fixture.detectChanges();
  }

  afterEach(() => http.verify());

  it('fetches the first page on init with page/page_size', async () => {
    await createComponent();
    const req = http.expectOne(firstPageUrl);
    expect(req.request.method).toBe('GET');
    req.flush(emptyPage);
  });

  it('shows an empty state when no classrooms are returned', async () => {
    await createComponent();
    http.expectOne(firstPageUrl).flush(emptyPage);
    fixture.detectChanges();
    expect(fixture.debugElement.query(By.css('[data-testid="empty"]'))).not.toBeNull();
  });

  it('renders one card per classroom with link to the detail', async () => {
    await createComponent();
    http
      .expectOne(firstPageUrl)
      .flush(pageOf([classroom('00000000-0000-0000-0000-000000000001')]));
    fixture.detectChanges();
    const cards = fixture.debugElement.queryAll(By.css('a[href*="/scheduling/classrooms/"]'));
    expect(cards.length).toBe(1);
    expect(cards[0].nativeElement.textContent).toContain('Aula 101');
  });

  it('shows a Load more button when total_pages is greater than page', async () => {
    await createComponent();
    http
      .expectOne(firstPageUrl)
      .flush(pageOf([classroom('00000000-0000-0000-0000-000000000001')], 1, 2));
    fixture.detectChanges();
    expect(fixture.debugElement.query(By.css('[data-testid="load-more"]'))).not.toBeNull();
  });

  it('searches server-side with q after the debounce', async () => {
    await createComponent();
    http.expectOne(firstPageUrl).flush(emptyPage);
    fixture.detectChanges();

    fixture.componentInstance['searchControl'].setValue('AULA');
    await new Promise((resolve) => setTimeout(resolve, 350));
    fixture.detectChanges();

    const searched = http.expectOne(
      (r) =>
        r.url === `${environment.apiBaseUrl}/classrooms` && r.params.get('q') === 'AULA',
    );
    expect(searched.request.params.get('page')).toBe('1');
    searched.flush(emptyPage);
    fixture.detectChanges();
    expect(fixture.debugElement.query(By.css('[data-testid="no-matches"]'))).not.toBeNull();
  });
});
