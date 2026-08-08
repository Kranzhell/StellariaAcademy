import { ComponentFixture, TestBed } from '@angular/core/testing';
import { provideHttpClient, withInterceptors } from '@angular/common/http';
import { HttpTestingController, provideHttpClientTesting } from '@angular/common/http/testing';
import { provideRouter } from '@angular/router';

import { baseUrlInterceptor } from '@core/http/base-url.interceptor';
import { EmployeeResponse } from '@features/directory/directory.types';
import { environment } from '@env/environment';

import { EmployeeDetailComponent } from './employee-detail.component';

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

describe('EmployeeDetailComponent', () => {
  let fixture: ComponentFixture<EmployeeDetailComponent>;
  let http: HttpTestingController;

  beforeEach(async () => {
    await TestBed.configureTestingModule({
      imports: [EmployeeDetailComponent],
      providers: [
        provideHttpClient(withInterceptors([baseUrlInterceptor])),
        provideHttpClientTesting(),
        provideRouter([]),
      ],
    }).compileComponents();
  });

  afterEach(() => http.verify());

  function render(id: string): void {
    fixture = TestBed.createComponent(EmployeeDetailComponent);
    http = TestBed.inject(HttpTestingController);
    fixture.componentRef.setInput('id', id);
    fixture.detectChanges();
  }

  it('fetches the employee by id on init', () => {
    render(employee.id);
    const req = http.expectOne(`${environment.apiBaseUrl}/employees/${employee.id}`);
    expect(req.request.method).toBe('GET');
    req.flush(employee);
  });

  it('renders the employee fields including the nested person', () => {
    render(employee.id);
    http.expectOne(`${environment.apiBaseUrl}/employees/${employee.id}`).flush(employee);
    fixture.detectChanges();
    const text = fixture.nativeElement.textContent;
    expect(text).toContain('Ada Lovelace');
    expect(text).toContain('Docente de Matemáticas');
    expect(text).toContain('EMP-001');
  });
});