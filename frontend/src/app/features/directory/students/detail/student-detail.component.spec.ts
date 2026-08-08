import { ComponentFixture, TestBed } from '@angular/core/testing';
import { provideHttpClient, withInterceptors } from '@angular/common/http';
import { HttpTestingController, provideHttpClientTesting } from '@angular/common/http/testing';
import { provideRouter } from '@angular/router';

import { baseUrlInterceptor } from '@core/http/base-url.interceptor';
import { StudentGuardianResponse, StudentResponse } from '@features/directory/directory.types';
import { environment } from '@env/environment';

import { StudentDetailComponent } from './student-detail.component';

const student: StudentResponse = {
  id: '00000000-0000-0000-0000-000000000020',
  person_id: '00000000-0000-0000-0000-000000000010',
  student_code: 'EST-001',
  admission_date: '2026-01-15',
  exit_date: null,
  person: {
    id: '00000000-0000-0000-0000-000000000010',
    first_names: 'Ada',
    last_names: 'Lovelace',
    document_type: null,
    document_number: null,
    birth_date: null,
    gender: 'female',
    address: null,
    phone: null,
    email: null,
  },
};

describe('StudentDetailComponent', () => {
  let fixture: ComponentFixture<StudentDetailComponent>;
  let http: HttpTestingController;

  beforeEach(async () => {
    await TestBed.configureTestingModule({
      imports: [StudentDetailComponent],
      providers: [
        provideHttpClient(withInterceptors([baseUrlInterceptor])),
        provideHttpClientTesting(),
        provideRouter([]),
      ],
    }).compileComponents();
  });

  afterEach(() => http.verify());

  function render(id: string): void {
    fixture = TestBed.createComponent(StudentDetailComponent);
    http = TestBed.inject(HttpTestingController);
    fixture.componentRef.setInput('id', id);
    fixture.detectChanges();
  }

  it('fetches the student and its linked guardians on init', () => {
    render(student.id);
    http.expectOne(`${environment.apiBaseUrl}/students/${student.id}`).flush(student);
    const linksReq = http.expectOne(
      `${environment.apiBaseUrl}/students/${student.id}/guardians`,
    );
    expect(linksReq.request.method).toBe('GET');
    linksReq.flush({ items: [], next_cursor: null });
  });

  it('renders the student fields', () => {
    render(student.id);
    http.expectOne(`${environment.apiBaseUrl}/students/${student.id}`).flush(student);
    http
      .expectOne(`${environment.apiBaseUrl}/students/${student.id}/guardians`)
      .flush({ items: [], next_cursor: null });
    fixture.detectChanges();
    const text = fixture.nativeElement.textContent;
    expect(text).toContain('Ada Lovelace');
    expect(text).toContain('EST-001');
  });

  it('renders the linked guardian rows with their relationship', () => {
    const link: StudentGuardianResponse = {
      id: '00000000-0000-0000-0000-000000000050',
      student_id: student.id,
      guardian_id: '00000000-0000-0000-0000-000000000040',
      relationship: 'Madre',
      is_primary: true,
      can_pick_up: true,
      receives_notifications: true,
    };
    render(student.id);
    http.expectOne(`${environment.apiBaseUrl}/students/${student.id}`).flush(student);
    http
      .expectOne(`${environment.apiBaseUrl}/students/${student.id}/guardians`)
      .flush({ items: [link], next_cursor: null });
    fixture.detectChanges();
    const text = fixture.nativeElement.textContent;
    expect(text).toContain('Madre');
    expect(text).toContain('Principal');
  });
});