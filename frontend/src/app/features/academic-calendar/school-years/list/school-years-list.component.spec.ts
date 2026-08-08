import { ComponentFixture, TestBed } from '@angular/core/testing';
import { provideRouter } from '@angular/router';
import { HttpTestingController, provideHttpClientTesting } from '@angular/common/http/testing';
import { provideHttpClient, withInterceptors } from '@angular/common/http';
import { By } from '@angular/platform-browser';

import { baseUrlInterceptor } from '@core/http/base-url.interceptor';
import { SchoolYearsListComponent } from './school-years-list.component';
import { environment } from '@env/environment';
import { SchoolYearResponse } from '@features/academic-calendar/academic-calendar.types';

const schoolYearFixture: SchoolYearResponse = {
  id: '00000000-0000-0000-0000-000000000001',
  code: '2025-2026',
  name: 'Año Escolar 2025–2026',
  start_date: '2025-09-01',
  end_date: '2026-06-30',
  is_current: true,
  is_archived: false,
};

describe('SchoolYearsListComponent', () => {
  let fixture: ComponentFixture<SchoolYearsListComponent>;
  let http: HttpTestingController;
  let initialRequest: import('@angular/common/http/testing').TestRequest;

  async function createComponent(): Promise<void> {
    await TestBed.configureTestingModule({
      imports: [SchoolYearsListComponent],
      providers: [
        provideRouter([]),
        provideHttpClient(withInterceptors([baseUrlInterceptor])),
        provideHttpClientTesting(),
      ],
    }).compileComponents();

    fixture = TestBed.createComponent(SchoolYearsListComponent);
    http = TestBed.inject(HttpTestingController);
    fixture.detectChanges();
    initialRequest = http.expectOne(`${environment.apiBaseUrl}/academic-calendar/school-years`);
  }

  afterEach(() => http.verify());

  it('fetches the first page on init without query params', async () => {
    await createComponent();
    expect(initialRequest.request.method).toBe('GET');
    expect(initialRequest.request.params.has('cursor')).toBe(false);
    expect(initialRequest.request.params.has('limit')).toBe(false);
    initialRequest.flush({ items: [], next_cursor: null });
  });

  it('shows an empty state when no school years are returned', async () => {
    await createComponent();
    initialRequest.flush({ items: [], next_cursor: null });
    fixture.detectChanges();
    const empty = fixture.debugElement.query(By.css('[data-testid="empty"]'));
    expect(empty).not.toBeNull();
  });

  it('renders one card per school year with link to the detail', async () => {
    await createComponent();
    initialRequest.flush({ items: [schoolYearFixture], next_cursor: null });
    fixture.detectChanges();
    const cards = fixture.debugElement.queryAll(By.css('a[href*="/academic-calendar/school-years/"]'));
    expect(cards.length).toBe(1);
    expect(cards[0].nativeElement.textContent).toContain('Año Escolar 2025–2026');
  });

  it('shows the current badge when is_current is true', async () => {
    await createComponent();
    initialRequest.flush({ items: [schoolYearFixture], next_cursor: null });
    fixture.detectChanges();
    expect(fixture.nativeElement.textContent).toContain('Actual');
  });

  it('shows a Load more button when next_cursor is non-null', async () => {
    await createComponent();
    initialRequest.flush({ items: [schoolYearFixture], next_cursor: 'opaque-token' });
    fixture.detectChanges();
    const btn = fixture.debugElement.query(By.css('[data-testid="load-more"]'));
    expect(btn).not.toBeNull();
  });

  it('hides the Load more button when next_cursor is null', async () => {
    await createComponent();
    initialRequest.flush({ items: [schoolYearFixture], next_cursor: null });
    fixture.detectChanges();
    const btn = fixture.debugElement.query(By.css('[data-testid="load-more"]'));
    expect(btn).toBeNull();
  });
});
