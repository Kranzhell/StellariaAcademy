import { ComponentFixture, TestBed } from '@angular/core/testing';
import { provideHttpClient, withInterceptors } from '@angular/common/http';
import { HttpTestingController, provideHttpClientTesting } from '@angular/common/http/testing';
import { provideRouter } from '@angular/router';
import { By } from '@angular/platform-browser';

import { baseUrlInterceptor } from '@core/http/base-url.interceptor';
import { EmployeeResponse, Page } from '@features/directory/directory.types';
import { environment } from '@env/environment';

import { EmployeesListComponent } from './employees-list.component';

const employee = (id: string, last: string, type: EmployeeResponse['employee_type']): EmployeeResponse => ({
  id,
  person_id: '00000000-0000-0000-0000-000000000010',
  employee_code: `EMP-${id.slice(0, 4)}`,
  employee_type: type,
  position: 'Docente',
  specialty: null,
  hired_on: null,
  ended_on: null,
  person: {
    id: '00000000-0000-0000-0000-000000000010',
    first_names: 'Ada',
    last_names: last,
    document_type: null,
    document_number: null,
    birth_date: null,
    gender: 'unspecified',
    address: null,
    phone: null,
    email: null,
  },
});

const emptyPage: Page<EmployeeResponse> = { items: [], next_cursor: null };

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
    fixture = TestBed.createComponent(EmployeesListComponent);
    http = TestBed.inject(HttpTestingController);
    fixture.detectChanges();
    initialRequest = http.expectOne(`${environment.apiBaseUrl}/employees`);
  }

  afterEach(() => http.verify());

  it('fetches the first page on init without query params', async () => {
    await createComponent();
    expect(initialRequest.request.method).toBe('GET');
    expect(initialRequest.request.params.has('employee_type')).toBe(false);
    initialRequest.flush(emptyPage);
  });

  it('renders one card per employee with link to the detail', async () => {
    await createComponent();
    initialRequest.flush({
      items: [employee('00000000-0000-0000-0000-000000000001', 'Lovelace', 'teacher')],
      next_cursor: null,
    });
    fixture.detectChanges();
    const cards = fixture.debugElement.queryAll(By.css('a[href*="/directory/employees/"]'));
    expect(cards.length).toBe(1);
    expect(cards[0].nativeElement.textContent).toContain('Lovelace');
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
});