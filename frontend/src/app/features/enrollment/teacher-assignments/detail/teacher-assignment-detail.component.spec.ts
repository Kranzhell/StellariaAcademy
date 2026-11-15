import { ComponentFixture, TestBed } from '@angular/core/testing';
import { provideHttpClient, withInterceptors } from '@angular/common/http';
import { HttpTestingController, provideHttpClientTesting } from '@angular/common/http/testing';
import { provideRouter } from '@angular/router';
import { By } from '@angular/platform-browser';

import { baseUrlInterceptor } from '@core/http/base-url.interceptor';
import { TeacherAssignmentResponse } from '@features/enrollment/enrollment.types';
import { environment } from '@env/environment';

import { TeacherAssignmentDetailComponent } from './teacher-assignment-detail.component';

const TA_ID = '00000000-0000-0000-0000-0000000000a1';
const ta: TeacherAssignmentResponse = {
  id: TA_ID,
  course_subject_id: '00000000-0000-0000-0000-0000000000c1',
  employee_id: '00000000-0000-0000-0000-0000000000c2',
  role: 'primary',
  status: 'active',
  valid_from: '2026-01-01',
  valid_until: null,
  workload_percentage: '100.00',
  course_subject: {
    id: '00000000-0000-0000-0000-0000000000c1',
    course_id: '00000000-0000-0000-0000-0000000000c3',
    subject_id: '00000000-0000-0000-0000-0000000000c4',
    subject_name: 'Física',
    course: {
      id: '00000000-0000-0000-0000-0000000000c3',
      section: 'A',
      school_year_id: '00000000-0000-0000-0000-0000000000c5',
      academic_level_id: '00000000-0000-0000-0000-0000000000c6',
      academic_level_name: '3.er Año',
      school_year_name: 'Año Escolar 2026-2027',
    },
  },
  employee: {
    id: '00000000-0000-0000-0000-0000000000c2',
    employee_code: 'EMP-1',
    employee_type: 'teacher',
    first_names: 'Ada',
    last_names: 'Lovelace',
  },
};

describe('TeacherAssignmentDetailComponent', () => {
  let fixture: ComponentFixture<TeacherAssignmentDetailComponent>;
  let http: HttpTestingController;

  async function createComponent(): Promise<void> {
    await TestBed.configureTestingModule({
      imports: [TeacherAssignmentDetailComponent],
      providers: [
        provideHttpClient(withInterceptors([baseUrlInterceptor])),
        provideHttpClientTesting(),
        provideRouter([]),
      ],
    }).compileComponents();
    fixture = TestBed.createComponent(TeacherAssignmentDetailComponent);
    fixture.componentRef.setInput('id', TA_ID);
    http = TestBed.inject(HttpTestingController);
    fixture.detectChanges();
  }

  afterEach(() => http.verify());

  it('fetches the assignment by id', async () => {
    await createComponent();
    const req = http.expectOne(`${environment.apiBaseUrl}/teacher-assignments/${TA_ID}`);
    expect(req.request.method).toBe('GET');
    req.flush(ta);
  });

  it('renders the role label and workload when loaded', async () => {
    await createComponent();
    http.expectOne(`${environment.apiBaseUrl}/teacher-assignments/${TA_ID}`).flush(ta);
    fixture.detectChanges();
    expect(fixture.nativeElement.textContent).toContain('Principal');
    expect(fixture.nativeElement.textContent).toContain('100.00%');
  });

  it('renders teacher, subject and course names without the raw course_subject UUID', async () => {
    await createComponent();
    http.expectOne(`${environment.apiBaseUrl}/teacher-assignments/${TA_ID}`).flush(ta);
    fixture.detectChanges();
    const text = fixture.nativeElement.textContent as string;
    expect(text).toContain('Lovelace, Ada');
    expect(text).toContain('Física');
    expect(text).toContain('3.er Año · Sección A');
    expect(text).not.toContain('00000000-0000-0000-0000-0000000000c1');
  });

  it('shows a not-found state when GET returns 404', async () => {
    await createComponent();
    http.expectOne(`${environment.apiBaseUrl}/teacher-assignments/${TA_ID}`).flush(
      { error: 'not_found', message: 'no existe' },
      { status: 404, statusText: 'Not Found' },
    );
    fixture.detectChanges();
    expect(fixture.debugElement.query(By.css('[data-testid="not-found"]'))).not.toBeNull();
  });
});