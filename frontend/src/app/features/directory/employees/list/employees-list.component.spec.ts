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
    initialRequest.flush(emptyPage);
  });

  it('renders one card per employee with link to the detail', async () => {
    await createComponent();
    initialRequest.flush(pageOf([employee('00000000-0000-0000-0000-000000000001', 'Lovelace', 'teacher')]));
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

  describe('create employee modal', () => {
    beforeEach(() => {
      if (!HTMLDialogElement.prototype.showModal) {
        HTMLDialogElement.prototype.showModal = function (): void {
          this.setAttribute('open', '');
        };
      }
      if (!HTMLDialogElement.prototype.close) {
        HTMLDialogElement.prototype.close = function (): void {
          this.removeAttribute('open');
        };
      }
    });

    it('opens the dialog when the create button is clicked', async () => {
      await createComponent();
      initialRequest.flush(emptyPage);
      fixture.detectChanges();

      fixture.debugElement.query(By.css('[data-testid="open-create"]')).nativeElement.click();
      fixture.detectChanges();

      const dialog = fixture.debugElement.query(By.css('dialog[open]'));
      expect(dialog).not.toBeNull();
    });

    it('POSTs the combined person + employee payload and prepends the result', async () => {
      await createComponent();
      initialRequest.flush(emptyPage);
      fixture.detectChanges();

      fixture.debugElement.query(By.css('[data-testid="open-create"]')).nativeElement.click();
      fixture.detectChanges();

      const component = fixture.componentInstance;
      component['createForm'].patchValue({
        first_names: 'Ada',
        last_names: 'Lovelace',
        employee_type: 'teacher',
        position: 'Docente titular',
      });

      // Avanzar 2 steps (Identidad -> Documento), el step 3 muestra submit.
      fixture.debugElement.query(By.css('[data-testid="wizard-next"]')).nativeElement.click();
      fixture.detectChanges();
      fixture.debugElement.query(By.css('[data-testid="wizard-next"]')).nativeElement.click();
      fixture.detectChanges();

      const submitBtn = fixture.debugElement.query(By.css('[data-testid="wizard-submit"]'))
        .nativeElement;
      submitBtn.click();
      fixture.detectChanges();

      const req = http.expectOne(`${environment.apiBaseUrl}/employees`);
      expect(req.request.method).toBe('POST');
      expect(req.request.body).toEqual({
        employee_type: 'teacher',
        person: {
          first_names: 'Ada',
          last_names: 'Lovelace',
          document_type: 'V',
          gender: 'female',
        },
        position: 'Docente titular',
      });
      req.flush(
        employee('00000000-0000-0000-0000-000000000888', 'Lovelace', 'teacher'),
      );
      fixture.detectChanges();

      const dialog = fixture.debugElement.query(By.css('dialog[open]'));
      expect(dialog).toBeNull();
      const cards = fixture.debugElement.queryAll(By.css('a[href*="/directory/employees/"]'));
      expect(cards[0].nativeElement.textContent).toContain('Lovelace');
    });

    it('surfaces the server error message inside the dialog when the POST fails', async () => {
      await createComponent();
      initialRequest.flush(emptyPage);
      fixture.detectChanges();

      fixture.debugElement.query(By.css('[data-testid="open-create"]')).nativeElement.click();
      fixture.detectChanges();

      const component = fixture.componentInstance;
      component['createForm'].patchValue({
        first_names: 'Ada',
        last_names: 'Lovelace',
        employee_type: 'teacher',
      });

      fixture.debugElement.query(By.css('[data-testid="wizard-next"]')).nativeElement.click();
      fixture.detectChanges();
      fixture.debugElement.query(By.css('[data-testid="wizard-next"]')).nativeElement.click();
      fixture.detectChanges();

      const submitBtn = fixture.debugElement.query(By.css('[data-testid="wizard-submit"]'))
        .nativeElement;
      submitBtn.click();
      fixture.detectChanges();

      const req = http.expectOne(`${environment.apiBaseUrl}/employees`);
      req.flush(
        { error: 'employee_code_taken', message: 'EMP-001 is already taken' },
        { status: 409, statusText: 'Conflict' },
      );
      fixture.detectChanges();

      const alert = fixture.debugElement.query(By.css('dialog [role="alert"]'));
      expect(alert?.nativeElement.textContent).toContain('EMP-001 is already taken');
      const dialog = fixture.debugElement.query(By.css('dialog[open]'));
      expect(dialog).not.toBeNull();
    });

    it('blocks advancement at step 0 when required fields are empty', async () => {
      await createComponent();
      initialRequest.flush(emptyPage);
      fixture.detectChanges();

      fixture.debugElement.query(By.css('[data-testid="open-create"]')).nativeElement.click();
      fixture.detectChanges();

      fixture.debugElement.query(By.css('[data-testid="wizard-next"]')).nativeElement.click();
      fixture.detectChanges();

      const component = fixture.componentInstance;
      expect(component['currentStep']()).toBe(0);
      expect(component['createForm'].controls.first_names.touched).toBe(true);
      expect(component['createForm'].controls.last_names.touched).toBe(true);
    });

    it('Atrás is disabled on step 0', async () => {
      await createComponent();
      initialRequest.flush(emptyPage);
      fixture.detectChanges();

      fixture.debugElement.query(By.css('[data-testid="open-create"]')).nativeElement.click();
      fixture.detectChanges();

      const prev = fixture.debugElement.query(By.css('[data-testid="wizard-prev"]')).nativeElement as HTMLButtonElement;
      expect(prev.disabled).toBe(true);
    });
  });
});