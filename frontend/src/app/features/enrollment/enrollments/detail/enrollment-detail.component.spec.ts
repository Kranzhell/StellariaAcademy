import { ComponentFixture, TestBed } from '@angular/core/testing';
import { provideHttpClient, withInterceptors } from '@angular/common/http';
import { HttpTestingController, provideHttpClientTesting } from '@angular/common/http/testing';
import { provideRouter } from '@angular/router';
import { By } from '@angular/platform-browser';

import { SessionService } from '@core/session/session.service';
import { baseUrlInterceptor } from '@core/http/base-url.interceptor';
import { EnrollmentResponse } from '@features/enrollment/enrollment.types';
import { environment } from '@env/environment';

import { EnrollmentDetailComponent } from './enrollment-detail.component';

const ENROLLMENT_ID = '00000000-0000-0000-0000-0000000000a1';
const enrollment: EnrollmentResponse = {
  id: ENROLLMENT_ID,
  student_id: '00000000-0000-0000-0000-0000000000d1',
  school_year_id: '00000000-0000-0000-0000-0000000000d2',
  course_id: '00000000-0000-0000-0000-0000000000d3',
  status: 'active',
  enrollment_date: '2026-09-01',
  withdrawal_date: null,
  student: {
    id: '00000000-0000-0000-0000-0000000000d1',
    student_code: 'EST-1',
    first_names: 'Ada',
    last_names: 'Lovelace',
  },
  course: {
    id: '00000000-0000-0000-0000-0000000000d3',
    section: 'A',
    school_year_id: '00000000-0000-0000-0000-0000000000d2',
    academic_level_id: '00000000-0000-0000-0000-0000000000d4',
    academic_level_name: '4.to Grado',
    school_year_name: 'Año Escolar 2026-2027',
  },
};

describe('EnrollmentDetailComponent', () => {
  let fixture: ComponentFixture<EnrollmentDetailComponent>;
  let http: HttpTestingController;

  async function createComponent(): Promise<void> {
    await TestBed.configureTestingModule({
      imports: [EnrollmentDetailComponent],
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
    fixture = TestBed.createComponent(EnrollmentDetailComponent);
    fixture.componentRef.setInput('id', ENROLLMENT_ID);
    http = TestBed.inject(HttpTestingController);
    fixture.detectChanges();
  }

  afterEach(() => http.verify());

  it('fetches the enrollment by id', async () => {
    await createComponent();
    const req = http.expectOne(`${environment.apiBaseUrl}/enrollments/${ENROLLMENT_ID}`);
    expect(req.request.method).toBe('GET');
    req.flush(enrollment);
  });

  it('renders the status badge and student code when loaded', async () => {
    await createComponent();
    http.expectOne(`${environment.apiBaseUrl}/enrollments/${ENROLLMENT_ID}`).flush(enrollment);
    fixture.detectChanges();
    expect(fixture.nativeElement.textContent).toContain('Activa');
    expect(fixture.nativeElement.textContent).toContain('EST-1');
  });

  it('shows a not-found state when GET returns 404', async () => {
    await createComponent();
    http.expectOne(`${environment.apiBaseUrl}/enrollments/${ENROLLMENT_ID}`).flush(
      { error: 'not_found', message: 'no existe' },
      { status: 404, statusText: 'Not Found' },
    );
    fixture.detectChanges();
    expect(fixture.debugElement.query(By.css('[data-testid="not-found"]'))).not.toBeNull();
  });

  it('renders student, course and school year names without uuid', async () => {
    await createComponent();
    http.expectOne(`${environment.apiBaseUrl}/enrollments/${ENROLLMENT_ID}`).flush(enrollment);
    fixture.detectChanges();
    const text = fixture.nativeElement.textContent as string;
    expect(text).toContain('Lovelace, Ada');
    expect(text).toContain('4.to Grado · Sección A');
    expect(text).toContain('Año Escolar 2026-2027');
    expect(text).not.toContain('00000000-0000-0000-0000-0000000000d2');
  });

  it('offers only the legal transitions from active', async () => {
    await createComponent();
    http.expectOne(`${environment.apiBaseUrl}/enrollments/${ENROLLMENT_ID}`).flush(enrollment);
    fixture.detectChanges();

    const options = fixture.componentInstance['statusOptions']().map(
      (option: { value: string }) => option.value,
    );
    expect(options).toEqual([
      'withdrawn',
      'transferred',
      'promoted',
      'repeating',
      'graduated',
      'cancelled',
    ]);
    expect(options).not.toContain('active');
  });

  it('hides the status change for terminal enrollments and explains why', async () => {
    await createComponent();
    http.expectOne(`${environment.apiBaseUrl}/enrollments/${ENROLLMENT_ID}`).flush({
      ...enrollment,
      status: 'withdrawn',
      withdrawal_date: '2026-10-01',
    });
    fixture.detectChanges();

    expect(fixture.debugElement.query(By.css('[data-testid="open-edit"]'))).toBeNull();
    const notice = fixture.debugElement.query(By.css('[data-testid="terminal-notice"]'));
    expect(notice).not.toBeNull();
    expect(notice.nativeElement.textContent).toContain('Estado final');
  });
});