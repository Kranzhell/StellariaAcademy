import { ComponentFixture, TestBed } from '@angular/core/testing';
import { provideHttpClient, withInterceptors } from '@angular/common/http';
import { HttpTestingController, provideHttpClientTesting } from '@angular/common/http/testing';
import { provideRouter } from '@angular/router';
import { By } from '@angular/platform-browser';

import { SessionService } from '@core/session/session.service';
import { baseUrlInterceptor } from '@core/http/base-url.interceptor';
import { Page, StudentResponse } from '@features/directory/directory.types';
import { environment } from '@env/environment';

import { StudentsListComponent } from './students-list.component';

const student = (id: string, last: string): StudentResponse => ({
  id,
  person_id: '00000000-0000-0000-0000-000000000010',
  student_code: `EST-${id.slice(0, 4)}`,
  admission_date: '2026-01-15',
  exit_date: null,
  person: {
    id: '00000000-0000-0000-0000-000000000010',
    first_names: 'Ada',
    last_names: last,
    document_type: 'V',
    document_number: '14820310',
    birth_date: null,
    gender: 'female',
    address: null,
    phone: null,
    email: null,
  },
  current_course: { id: 'course-1', level_name: '4.º Grado', section: 'A' },
  primary_guardian: {
    id: 'guardian-1',
    first_names: 'Rosa',
    last_names: 'Madre',
    relationship: 'mother',
    document_number: '12345678',
  },
});

function pageOf(
  items: StudentResponse[],
  page = 1,
  totalPages = 1,
): Page<StudentResponse> {
  return {
    items,
    page,
    page_size: 25,
    total_pages: totalPages,
    total_items: items.length,
  };
}

const emptyPage = pageOf([]);

describe('StudentsListComponent', () => {
  let fixture: ComponentFixture<StudentsListComponent>;
  let http: HttpTestingController;
  let initialRequest: import('@angular/common/http/testing').TestRequest;

  async function createComponent(): Promise<void> {
    await TestBed.configureTestingModule({
      imports: [StudentsListComponent],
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
    fixture = TestBed.createComponent(StudentsListComponent);
    http = TestBed.inject(HttpTestingController);
    fixture.detectChanges();
    initialRequest = http.expectOne(
      `${environment.apiBaseUrl}/students?page=1&page_size=25`,
    );
  }

  afterEach(() => http.verify());

  it('fetches the first page on init', async () => {
    await createComponent();
    expect(initialRequest.request.method).toBe('GET');
    initialRequest.flush(emptyPage);
  });

  it('renders one detail link per student with code, guardian and course', async () => {
    await createComponent();
    initialRequest.flush(pageOf([student('00000000-0000-0000-0000-000000000001', 'Lovelace')]));
    fixture.detectChanges();
    const links = fixture.debugElement.queryAll(
      By.css('[data-testid="student-row"], [data-testid="student-card"]'),
    );
    expect(links.length).toBe(2);
    const text = fixture.nativeElement.textContent;
    expect(text).toContain('Lovelace');
    expect(text).toContain('EST-0000');
    expect(text).toContain('Rosa Madre');
    expect(text).toContain('4.º Grado «A»');
  });

  it('shows the empty state when no students are returned', async () => {
    await createComponent();
    initialRequest.flush(emptyPage);
    fixture.detectChanges();
    const empty = fixture.debugElement.query(By.css('[data-testid="empty"]'));
    expect(empty).not.toBeNull();
  });

  it('links the create button to the standalone creation route', async () => {
    await createComponent();
    initialRequest.flush(emptyPage);
    fixture.detectChanges();
    const link = fixture.debugElement.query(By.css('[data-testid="open-create"]'));
    expect(link).not.toBeNull();
    expect(link.nativeElement.getAttribute('href')).toBe('/directory/students/new');
  });

  it('does not render the retired Personas tab', async () => {
    await createComponent();
    initialRequest.flush(emptyPage);
    fixture.detectChanges();
    const nav = fixture.debugElement.query(By.css('nav[aria-label="Secciones del directorio"]'));
    expect(nav.nativeElement.textContent).not.toContain('Personas');
    const links = fixture.debugElement.queryAll(
      By.css('nav[aria-label="Secciones del directorio"] a'),
    );
    expect(links.map((l) => l.nativeElement.getAttribute('href'))).toEqual([
      '/directory/employees',
      '/directory/students',
      '/directory/guardians',
    ]);
  });

  it('sends the search term to the server after debounce', async () => {
    await createComponent();
    initialRequest.flush(emptyPage);
    fixture.detectChanges();

    const component = fixture.componentInstance;
    component['searchControl'].setValue('Ada');
    await new Promise((resolve) => setTimeout(resolve, 350));
    fixture.detectChanges();

    const req = http.expectOne((r) => r.url === `${environment.apiBaseUrl}/students`);
    expect(req.request.params.get('q')).toBe('Ada');
    expect(req.request.params.get('page')).toBe('1');
    req.flush(emptyPage);
    fixture.detectChanges();
    expect(fixture.debugElement.query(By.css('[data-testid="no-matches"]'))).not.toBeNull();
  });

  it('reloads with enrollment_status when the filter changes', async () => {
    await createComponent();
    initialRequest.flush(emptyPage);
    fixture.detectChanges();

    const select = fixture.debugElement.query(By.css('[data-testid="enrollment-filter"]'));
    select.nativeElement.value = 'enrolled';
    select.nativeElement.dispatchEvent(new Event('change', { bubbles: true }));
    fixture.detectChanges();

    const req = http.expectOne((r) => r.url === `${environment.apiBaseUrl}/students`);
    expect(req.request.params.get('enrollment_status')).toBe('enrolled');
    req.flush(emptyPage);
  });

  it('clears the server search and reloads the first page', async () => {
    await createComponent();
    initialRequest.flush(emptyPage);
    fixture.detectChanges();

    const component = fixture.componentInstance;
    component['searchControl'].setValue('Ada');
    await new Promise((resolve) => setTimeout(resolve, 350));
    http.expectOne((r) => r.url === `${environment.apiBaseUrl}/students`).flush(emptyPage);
    fixture.detectChanges();

    component['clearSearch']();
    fixture.detectChanges();
    const cleared = http.expectOne(
      `${environment.apiBaseUrl}/students?page=1&page_size=25`,
    );
    expect(cleared.request.params.has('q')).toBe(false);
    cleared.flush(emptyPage);
  });
});
