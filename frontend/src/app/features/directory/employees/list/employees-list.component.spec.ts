import { ComponentFixture, TestBed } from '@angular/core/testing';
import { provideHttpClient, withInterceptors } from '@angular/common/http';
import { HttpTestingController, provideHttpClientTesting } from '@angular/common/http/testing';
import { provideRouter } from '@angular/router';
import { By } from '@angular/platform-browser';

import { SessionService } from '@core/session/session.service';
import { baseUrlInterceptor } from '@core/http/base-url.interceptor';
import { EmployeeResponse, Page } from '@features/directory/directory.types';
import { environment } from '@env/environment';

import { EmployeesListComponent } from './employees-list.component';

const employee = (
  id: string,
  last: string,
  type: EmployeeResponse['employee_type'],
  has_user = false,
  user_active = false,
): EmployeeResponse => ({
  id,
  person_id: '00000000-0000-0000-0000-000000000010',
  employee_code: `EMP-${id.slice(0, 4)}`,
  employee_type: type,
  position: 'Docente',
  specialty: null,
  hired_on: null,
  ended_on: null,
  has_user,
  user_active,
  person: {
    id: '00000000-0000-0000-0000-000000000010',
    first_names: 'Ada',
    last_names: last,
    document_type: 'V',
    document_number: '14820310',
    birth_date: null,
    gender: 'unspecified',
    address: null,
    phone: null,
    email: null,
  },
});

function pageOf(
  items: EmployeeResponse[],
  page = 1,
  totalPages = 1,
): Page<EmployeeResponse> {
  return {
    items,
    page,
    page_size: 25,
    total_pages: totalPages,
    total_items: items.length,
  };
}

const emptyPage = pageOf([]);

describe('EmployeesListComponent', () => {
  let fixture: ComponentFixture<EmployeesListComponent>;
  let http: HttpTestingController;
  let initialRequest: import('@angular/common/http/testing').TestRequest;

  async function createComponent(): Promise<void> {
    await TestBed.configureTestingModule({
      imports: [EmployeesListComponent],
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
    fixture = TestBed.createComponent(EmployeesListComponent);
    http = TestBed.inject(HttpTestingController);
    fixture.detectChanges();
    initialRequest = http.expectOne(
      `${environment.apiBaseUrl}/employees?page=1&page_size=25`,
    );
  }

  afterEach(() => http.verify());

  it('fetches the first page on init without query params', async () => {
    await createComponent();
    expect(initialRequest.request.method).toBe('GET');
    expect(initialRequest.request.params.has('employee_type')).toBe(false);
    expect(initialRequest.request.params.has('q')).toBe(false);
    initialRequest.flush(emptyPage);
  });

  it('renders one detail link per employee with link to the detail', async () => {
    await createComponent();
    initialRequest.flush(pageOf([employee('00000000-0000-0000-0000-000000000001', 'Lovelace', 'teacher')]));
    fixture.detectChanges();
    const links = fixture.debugElement.queryAll(
      By.css('[data-testid="employee-row"], [data-testid="employee-card"]'),
    );
    expect(links.length).toBe(2);
    expect(fixture.nativeElement.textContent).toContain('Lovelace');
  });

  it('shows the empty state when no employees are returned', async () => {
    await createComponent();
    initialRequest.flush(emptyPage);
    fixture.detectChanges();
    const empty = fixture.debugElement.query(By.css('[data-testid="empty"]'));
    expect(empty).not.toBeNull();
  });

  it('forwards employee_type when a filter chip is selected', async () => {
    await createComponent();
    initialRequest.flush(emptyPage);
    fixture.detectChanges();
    const teacherChip = fixture.debugElement.query(By.css('[data-testid="filter-teacher"]'));
    teacherChip.nativeElement.click();
    fixture.detectChanges();
    const req = http.expectOne((r) => r.url === `${environment.apiBaseUrl}/employees`);
    expect(req.request.params.get('employee_type')).toBe('teacher');
    req.flush(emptyPage);
  });

  it('shows Con acceso solo when the user exists and is active', async () => {
    await createComponent();
    initialRequest.flush(
      pageOf([
        employee('00000000-0000-0000-0000-000000000001', 'Activo', 'teacher', true, true),
        employee('00000000-0000-0000-0000-000000000002', 'Inactivo', 'teacher', true, false),
      ]),
    );
    fixture.detectChanges();
    const text = fixture.nativeElement.textContent;
    expect(text).toContain('Con acceso');
    expect(text).toContain('Sin acceso');
  });

  it('links the create button to the standalone creation route', async () => {
    await createComponent();
    initialRequest.flush(emptyPage);
    fixture.detectChanges();
    const link = fixture.debugElement.query(By.css('[data-testid="open-create"]'));
    expect(link).not.toBeNull();
    expect(link.nativeElement.getAttribute('href')).toBe('/directory/employees/new');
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
    component['searchControl'].setValue('Lovelace');
    await new Promise((resolve) => setTimeout(resolve, 350));
    fixture.detectChanges();

    const req = http.expectOne((r) => r.url === `${environment.apiBaseUrl}/employees`);
    expect(req.request.params.get('q')).toBe('Lovelace');
    expect(req.request.params.get('page')).toBe('1');
    req.flush(emptyPage);
    fixture.detectChanges();
    expect(fixture.debugElement.query(By.css('[data-testid="no-matches"]'))).not.toBeNull();
  });
});
