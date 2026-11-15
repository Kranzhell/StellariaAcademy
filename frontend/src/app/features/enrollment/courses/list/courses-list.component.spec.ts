import { ComponentFixture, TestBed } from '@angular/core/testing';
import { provideHttpClient, withInterceptors } from '@angular/common/http';
import { HttpTestingController, provideHttpClientTesting } from '@angular/common/http/testing';
import { provideRouter } from '@angular/router';
import { By } from '@angular/platform-browser';

import { Role } from '@core/auth/permissions';
import { baseUrlInterceptor } from '@core/http/base-url.interceptor';
import { SessionService } from '@core/session/session.service';
import { CourseResponse, Page } from '@features/enrollment/enrollment.types';
import { environment } from '@env/environment';

import { CoursesListComponent } from './courses-list.component';

const course = (id: string, homeroomTeacherId: string | null): CourseResponse => ({
  id,
  school_year_id: '00000000-0000-0000-0000-0000000000a1',
  academic_level_id: '00000000-0000-0000-0000-0000000000a2',
  section: 'A',
  homeroom_teacher_id: homeroomTeacherId,
  max_capacity: 30,
  grading_regime: 'quantitative_1_20',
  school_year: { id: '00000000-0000-0000-0000-0000000000a1', code: '2026', name: 'Año 2026' },
  academic_level: {
    id: '00000000-0000-0000-0000-0000000000a2',
    level_number: 1,
    name: '1er nivel',
    stage: 'high_school',
    grading_regime: 'quantitative_1_20',
  },
});

function pageOf(
  items: CourseResponse[],
  page = 1,
  totalPages = 1,
): Page<CourseResponse> {
  return {
    items,
    page,
    page_size: 25,
    total_pages: totalPages,
    total_items: items.length,
  };
}

const emptyPage = pageOf([]);
const TEACHER_ID = '00000000-0000-0000-0000-0000000000b1';

describe('CoursesListComponent', () => {
  let fixture: ComponentFixture<CoursesListComponent>;
  let http: HttpTestingController;

  async function createComponent(role?: Role): Promise<void> {
    sessionStorage.clear();
    await TestBed.configureTestingModule({
      imports: [CoursesListComponent],
      providers: [
        provideHttpClient(withInterceptors([baseUrlInterceptor])),
        provideHttpClientTesting(),
        provideRouter([]),
      ],
    }).compileComponents();
    if (role) {
      TestBed.inject(SessionService).start({
        token: 'jwt-fake',
        username: 'teacher',
        expires_at: '2030-01-01T00:00:00Z',
        user_id: '00000000-0000-0000-0000-0000000000b0',
        employee_id: TEACHER_ID,
        email: `${role}@example.com`,
        role,
      });
    }
    fixture = TestBed.createComponent(CoursesListComponent);
    http = TestBed.inject(HttpTestingController);
  }

  afterEach(() => http.verify());

  it('fetches the first page on init with page/page_size', async () => {
    await createComponent();
    fixture.detectChanges();
    const req = http.expectOne(`${environment.apiBaseUrl}/courses?page=1&page_size=25`);
    expect(req.request.method).toBe('GET');
    expect(req.request.params.get('page')).toBe('1');
    expect(req.request.params.get('page_size')).toBe('25');
    req.flush(emptyPage);
  });

  it('shows an empty state when no courses are returned', async () => {
    await createComponent();
    fixture.detectChanges();
    http.expectOne(`${environment.apiBaseUrl}/courses?page=1&page_size=25`).flush(emptyPage);
    fixture.detectChanges();
    expect(fixture.debugElement.query(By.css('[data-testid="empty"]'))).not.toBeNull();
  });

  it('renders one card per course with link to the detail', async () => {
    await createComponent();
    fixture.detectChanges();
    http.expectOne(`${environment.apiBaseUrl}/courses?page=1&page_size=25`).flush(
      pageOf([course('00000000-0000-0000-0000-000000000001', null)]),
    );
    fixture.detectChanges();
    const cards = fixture.debugElement.queryAll(By.css('a[href*="/enrollment/courses/"]'));
    expect(cards.length).toBe(1);
  });

  it('shows the homeroom-filter banner when the role is Teacher', async () => {
    await createComponent(Role.Teacher);
    fixture.detectChanges();
    http.expectOne(`${environment.apiBaseUrl}/courses?page=1&page_size=25`).flush(emptyPage);
    fixture.detectChanges();
    expect(
      fixture.debugElement.query(By.css('[data-testid="homeroom-filter-banner"]')),
    ).not.toBeNull();
  });

  it('hides the homeroom-filter banner when the role is Director', async () => {
    await createComponent(Role.Director);
    fixture.detectChanges();
    http.expectOne(`${environment.apiBaseUrl}/courses?page=1&page_size=25`).flush(emptyPage);
    fixture.detectChanges();
    expect(
      fixture.debugElement.query(By.css('[data-testid="homeroom-filter-banner"]')),
    ).toBeNull();
  });

  it('hides the create button for Administrative (no CourseManage)', async () => {
    await createComponent(Role.Administrative);
    fixture.detectChanges();
    http.expectOne(`${environment.apiBaseUrl}/courses?page=1&page_size=25`).flush(emptyPage);
    fixture.detectChanges();
    expect(fixture.debugElement.query(By.css('[data-testid="open-create"]'))).toBeNull();
  });

  it('shows the create button for Director (CourseManage)', async () => {
    await createComponent(Role.Director);
    fixture.detectChanges();
    http.expectOne(`${environment.apiBaseUrl}/courses?page=1&page_size=25`).flush(emptyPage);
    fixture.detectChanges();
    expect(fixture.debugElement.query(By.css('[data-testid="open-create"]'))).not.toBeNull();
  });

  it('shows a retryable error state when the GET fails instead of an empty list', async () => {
    await createComponent();
    fixture.detectChanges();
    http.expectOne(`${environment.apiBaseUrl}/courses?page=1&page_size=25`).flush(
      { error: 'internal_error', description: 'Fallo del servidor' },
      { status: 500, statusText: 'Server Error' },
    );
    fixture.detectChanges();

    const error = fixture.debugElement.query(By.css('[data-testid="load-error"]'));
    expect(error).not.toBeNull();
    expect(error.nativeElement.textContent).toContain('Fallo del servidor');
    expect(fixture.debugElement.query(By.css('[data-testid="empty"]'))).toBeNull();

    error.query(By.css('button')).nativeElement.click();
    http.expectOne(`${environment.apiBaseUrl}/courses?page=1&page_size=25`).flush(emptyPage);
    fixture.detectChanges();

    expect(fixture.debugElement.query(By.css('[data-testid="load-error"]'))).toBeNull();
  });
});