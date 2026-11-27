import { ComponentFixture, TestBed } from '@angular/core/testing';
import { provideHttpClient, withInterceptors } from '@angular/common/http';
import { HttpTestingController, provideHttpClientTesting } from '@angular/common/http/testing';
import { provideRouter, Route } from '@angular/router';
import { By } from '@angular/platform-browser';

import { SessionService } from '@core/session/session.service';
import { baseUrlInterceptor } from '@core/http/base-url.interceptor';
import { EmployeeResponse } from '@features/directory/directory.types';
import { UserPage, UserResponse } from '@features/identity/identity.types';
import { environment } from '@env/environment';

import { EmployeeDetailComponent } from './employee-detail.component';
import { EmployeesListComponent } from '../list/employees-list.component';

const employee: EmployeeResponse = {
  id: '00000000-0000-0000-0000-000000000010',
  person_id: '00000000-0000-0000-0000-000000000020',
  employee_code: 'EMP-001',
  employee_type: 'teacher',
  position: 'Docente de Matemáticas',
  specialty: 'Álgebra',
  hired_on: '2026-01-15',
  ended_on: null,
  person: {
    id: '00000000-0000-0000-0000-000000000020',
    first_names: 'Ada',
    last_names: 'Lovelace',
    document_type: 'V',
    document_number: '12345678',
    birth_date: null,
    gender: 'female',
    address: null,
    phone: null,
    email: null,
  },
};

const emptyUsers: UserPage = {
  items: [],
  page: 1,
  page_size: 25,
  total_pages: 0,
  total_items: 0,
};

describe('EmployeeDetailComponent', () => {
  let fixture: ComponentFixture<EmployeeDetailComponent>;
  let http: HttpTestingController;

  beforeEach(async () => {
    await TestBed.configureTestingModule({
      imports: [EmployeeDetailComponent],
      providers: [
        provideHttpClient(withInterceptors([baseUrlInterceptor])),
        provideHttpClientTesting(),
        provideRouter([
          { path: 'directory/employees', component: EmployeesListComponent },
        ] as Route[]),
      ],
    }).compileComponents();
  });

  afterEach(() => http.verify());

  function render(id: string): void {
    TestBed.inject(SessionService).start({
      token: 'jwt-test',
      username: 'director',
      expires_at: '2030-01-01T00:00:00Z',
      user_id: '00000000-0000-0000-0000-000000000001',
      employee_id: null,
      email: 'director@example.com',
      role: 'director',
    });
    fixture = TestBed.createComponent(EmployeeDetailComponent);
    http = TestBed.inject(HttpTestingController);
    fixture.componentRef.setInput('id', id);
    fixture.detectChanges();
  }

  function flushEmployee(
    response: EmployeeResponse = employee,
    users: UserPage = emptyUsers,
  ): void {
    http.expectOne(`${environment.apiBaseUrl}/employees/${response.id}`).flush(response);
    http
      .expectOne(`${environment.apiBaseUrl}/users?employee_id=${response.id}`)
      .flush(users);
    fixture.detectChanges();
  }

  it('fetches the employee by id on init', () => {
    render(employee.id);
    const req = http.expectOne(`${environment.apiBaseUrl}/employees/${employee.id}`);
    expect(req.request.method).toBe('GET');
    req.flush(employee);
    http
      .expectOne(`${environment.apiBaseUrl}/users?employee_id=${employee.id}`)
      .flush(emptyUsers);
  });

  it('renders the employee fields including the nested person', () => {
    render(employee.id);
    flushEmployee();
    const text = fixture.nativeElement.textContent;
    expect(text).toContain('Ada Lovelace');
    expect(text).toContain('Docente de Matemáticas');
    expect(text).toContain('EMP-001');
  });

  describe('edit employee modal', () => {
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

    it('opens the dialog prefilled with the current values', () => {
      render(employee.id);
      flushEmployee();

      fixture.debugElement.query(By.css('[data-testid="edit-employee"]')).nativeElement.click();
      fixture.detectChanges();

      const positionInput = fixture.debugElement.query(By.css('#edit-emp-position'));
      expect((positionInput.nativeElement as HTMLInputElement).value).toBe('Docente de Matemáticas');
      expect(fixture.debugElement.query(By.css('#edit-emp-specialty'))).toBeNull();
    });

    it('sends ended_on null when the field is emptied (reactivar al empleado)', () => {
      const withEndDate: EmployeeResponse = { ...employee, ended_on: '2026-06-30' };
      render(employee.id);
      flushEmployee(withEndDate);

      fixture.debugElement.query(By.css('[data-testid="edit-employee"]')).nativeElement.click();
      fixture.detectChanges();

      const component = fixture.componentInstance;
      component['editForm'].patchValue({ ended_on: '' });

      fixture.debugElement
        .query(By.css('stl-form-dialog button[type="submit"]'))
        .nativeElement.click();
      fixture.detectChanges();

      const req = http.expectOne(`${environment.apiBaseUrl}/employees/${employee.id}`);
      expect(req.request.body.ended_on).toBeNull();
      req.flush({ ...employee, ended_on: null });
      fixture.detectChanges();
    });

    it('asks for confirmation before changing employee_type', () => {
      render(employee.id);
      flushEmployee();

      fixture.debugElement.query(By.css('[data-testid="edit-employee"]')).nativeElement.click();
      fixture.detectChanges();

      const component = fixture.componentInstance;
      component['editForm'].patchValue({ employee_type: 'coordinator' });
      fixture.debugElement
        .query(By.css('stl-form-dialog button[type="submit"]'))
        .nativeElement.click();
      fixture.detectChanges();

      // Todavía no se persiste nada: primero se explica el impacto en el rol.
      http.expectNone(`${environment.apiBaseUrl}/employees/${employee.id}`);
      expect(fixture.nativeElement.textContent).toContain('define su rol de acceso');

      fixture.debugElement
        .query(By.css('[data-testid="confirm-neutral"]'))
        .nativeElement.click();
      fixture.detectChanges();

      const req = http.expectOne(`${environment.apiBaseUrl}/employees/${employee.id}`);
      expect(req.request.method).toBe('PATCH');
      expect(req.request.body.employee_type).toBe('coordinator');
      req.flush({ ...employee, employee_type: 'coordinator' });
      fixture.detectChanges();

      expect(fixture.nativeElement.textContent).toContain('Coordinador');
    });

    it('PATCHes the form payload and updates the displayed employee', () => {
      render(employee.id);
      flushEmployee();

      fixture.debugElement.query(By.css('[data-testid="edit-employee"]')).nativeElement.click();
      fixture.detectChanges();

      const component = fixture.componentInstance;
      component['editForm'].patchValue({ position: 'Docente titular' });

      const submitBtn = fixture.debugElement.query(By.css('stl-form-dialog button[type="submit"]'))
        .nativeElement;
      submitBtn.click();
      fixture.detectChanges();

      const req = http.expectOne(`${environment.apiBaseUrl}/employees/${employee.id}`);
      expect(req.request.method).toBe('PATCH');
      expect(req.request.body).toEqual({
        employee_code: 'EMP-001',
        employee_type: 'teacher',
        position: 'Docente titular',
        hired_on: '2026-01-15',
        ended_on: null,
      });
      req.flush({ ...employee, position: 'Docente titular', specialty: 'Cálculo' });
      fixture.detectChanges();

      const dialog = fixture.debugElement.query(By.css('dialog[open]'));
      expect(dialog).toBeNull();
      expect(fixture.nativeElement.textContent).toContain('Cálculo');
    });
  });

  describe('editar datos personales', () => {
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

    it('abre el diálogo reutilizable y recarga la ficha tras guardar', () => {
      render(employee.id);
      flushEmployee();

      fixture.debugElement
        .query(By.css('[data-testid="edit-personal-data"]'))
        .nativeElement.click();
      fixture.detectChanges();

      const dialog = fixture.debugElement.query(By.css('stl-person-edit-dialog'));
      expect(dialog).not.toBeNull();
      const document = dialog.query(By.css('#person-edit-document-number'))
        .nativeElement as HTMLInputElement;
      expect(document.value).toBe('12.345.678');
      document.value = '12.345.679';
      document.dispatchEvent(new Event('input'));
      fixture.detectChanges();

      dialog.query(By.css('button[type="submit"]')).nativeElement.click();
      fixture.detectChanges();
      const req = http.expectOne(`${environment.apiBaseUrl}/people/${employee.person_id}`);
      expect(req.request.method).toBe('PATCH');
      expect(req.request.body.document_number).toBe('12345679');
      expect(req.request.body.document_type).toBe('V');
      req.flush({ ...employee.person, document_number: '12345679' });
      fixture.detectChanges();

      http.expectOne(`${environment.apiBaseUrl}/employees/${employee.id}`).flush(employee);
      http
        .expectOne(`${environment.apiBaseUrl}/users?employee_id=${employee.id}`)
        .flush(emptyUsers);
      fixture.detectChanges();
      expect(fixture.nativeElement.textContent).toContain('Ada Lovelace');
    });
  });

  describe('system access card', () => {
    const account: UserResponse = {
      user_id: '00000000-0000-0000-0000-0000000000a1',
      username: 'ada.lovelace',
      email: 'ada@test.edu',
      status: 'active',
      employee_id: employee.id,
      created_at: '2026-01-01T00:00:00Z',
    };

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

    it('offers to enable access when the employee has no account', () => {
      render(employee.id);
      flushEmployee();

      expect(
        fixture.debugElement.query(By.css('[data-testid="enable-system-access"]')),
      ).not.toBeNull();
      expect(fixture.nativeElement.textContent).toContain('todavía no tiene cuenta');
    });

    it('creates the account from the card and shows it', () => {
      render(employee.id);
      flushEmployee();

      fixture.debugElement
        .query(By.css('[data-testid="enable-system-access"]'))
        .nativeElement.click();
      fixture.detectChanges();

      const component = fixture.componentInstance;
      component['createAccountForm'].patchValue({
        username: 'ada.lovelace',
        email: 'ada@test.edu',
      });
      fixture.detectChanges();

      const formEl = fixture.debugElement.query(
        By.css(`#${component['createAccountFormId']}`),
      ).nativeElement as HTMLFormElement;
      formEl.dispatchEvent(new Event('submit', { bubbles: true, cancelable: true }));
      fixture.detectChanges();

      const req = http.expectOne(`${environment.apiBaseUrl}/users`);
      expect(req.request.method).toBe('POST');
      expect(req.request.body).toEqual({
        employee_id: employee.id,
        username: 'ada.lovelace',
        email: 'ada@test.edu',
      });
      req.flush({ ...account, must_change_password: true, temporary_password: 'Stellaria4829' });
      fixture.detectChanges();
      expect(fixture.nativeElement.textContent).toContain('Stellaria4829');
      fixture.debugElement
        .query(By.css('[data-testid="temporary-password-done"]'))
        .nativeElement.click();
      fixture.detectChanges();
      http
        .expectOne(`${environment.apiBaseUrl}/users?employee_id=${employee.id}`)
        .flush({ ...emptyUsers, items: [account], total_items: 1 });
      fixture.detectChanges();

      const text = fixture.nativeElement.textContent;
      expect(text).toContain('ada.lovelace');
      expect(text).toContain('Activo');
    });

    it('resets the password of the linked account', () => {
      render(employee.id);
      flushEmployee(employee, { ...emptyUsers, items: [account], total_items: 1 });

      fixture.debugElement
        .query(By.css('[data-testid="reset-user-password"]'))
        .nativeElement.click();
      fixture.detectChanges();

      const component = fixture.componentInstance;
      component['submitResetPassword']();
      fixture.detectChanges();

      const req = http.expectOne(
        `${environment.apiBaseUrl}/users/${account.user_id}/reset-password`,
      );
      expect(req.request.method).toBe('POST');
      expect(req.request.body).toBeNull();
      req.flush({ ...account, must_change_password: true, temporary_password: 'Stellaria4829' });
      fixture.detectChanges();
      expect(fixture.nativeElement.textContent).toContain('Stellaria4829');
      fixture.debugElement
        .query(By.css('[data-testid="temporary-password-done"]'))
        .nativeElement.click();
      fixture.detectChanges();
      http
        .expectOne(`${environment.apiBaseUrl}/users?employee_id=${employee.id}`)
        .flush({ ...emptyUsers, items: [account], total_items: 1 });
      fixture.detectChanges();
    });
  });

  describe('delete employee confirmation', () => {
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

    it('opens the confirm dialog and DELETEs the employee on confirm', () => {
      render(employee.id);
      flushEmployee();

      fixture.debugElement.query(By.css('[data-testid="delete-employee"]')).nativeElement.click();
      fixture.detectChanges();

      const dangerBtn = fixture.debugElement.query(By.css('[data-testid="confirm-danger"]'));
      expect(dangerBtn).not.toBeNull();

      dangerBtn.nativeElement.click();
      fixture.detectChanges();

      const req = http.expectOne(`${environment.apiBaseUrl}/employees/${employee.id}`);
      expect(req.request.method).toBe('DELETE');
      req.flush(null);
      fixture.detectChanges();
    });
  });
});