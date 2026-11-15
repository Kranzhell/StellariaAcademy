import { ComponentFixture, TestBed } from '@angular/core/testing';
import { provideHttpClient, withInterceptors } from '@angular/common/http';
import { HttpTestingController, provideHttpClientTesting } from '@angular/common/http/testing';
import { provideRouter } from '@angular/router';
import { By } from '@angular/platform-browser';

import { SessionService } from '@core/session/session.service';
import { baseUrlInterceptor } from '@core/http/base-url.interceptor';
import { ClassroomResponse } from '@features/scheduling/scheduling.types';
import { environment } from '@env/environment';

import { ClassroomDetailComponent } from './classroom-detail.component';

const CLASSROOM_ID = '00000000-0000-0000-0000-0000000000a1';
const classroom: ClassroomResponse = {
  id: CLASSROOM_ID,
  code: 'AULA-1',
  name: 'Aula 101',
  capacity: 30,
  created_at: '2026-08-12T00:00:00Z',
  updated_at: '2026-08-12T00:00:00Z',
};

describe('ClassroomDetailComponent', () => {
  let fixture: ComponentFixture<ClassroomDetailComponent>;
  let http: HttpTestingController;

  async function createComponent(): Promise<void> {
    await TestBed.configureTestingModule({
      imports: [ClassroomDetailComponent],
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
    fixture = TestBed.createComponent(ClassroomDetailComponent);
    fixture.componentRef.setInput('id', CLASSROOM_ID);
    http = TestBed.inject(HttpTestingController);
    fixture.detectChanges();
  }

  afterEach(() => http.verify());

  it('fetches the classroom by id', async () => {
    await createComponent();
    const req = http.expectOne(`${environment.apiBaseUrl}/classrooms/${CLASSROOM_ID}`);
    expect(req.request.method).toBe('GET');
    req.flush(classroom);
  });

  it('renders the code and capacity when loaded', async () => {
    await createComponent();
    http.expectOne(`${environment.apiBaseUrl}/classrooms/${CLASSROOM_ID}`).flush(classroom);
    fixture.detectChanges();
    expect(fixture.nativeElement.textContent).toContain('AULA-1');
    expect(fixture.nativeElement.textContent).toContain('30 puestos');
  });

  it('links to the weekly schedule filtered by this classroom', async () => {
    await createComponent();
    http.expectOne(`${environment.apiBaseUrl}/classrooms/${CLASSROOM_ID}`).flush(classroom);
    fixture.detectChanges();
    const link = fixture.debugElement.query(By.css('[data-testid="classroom-schedule"]'));
    expect(link).not.toBeNull();
    expect(link.nativeElement.getAttribute('href')).toContain(
      `/scheduling/schedule-slots?classroom_id=${CLASSROOM_ID}`,
    );
  });

  it('shows a not-found state when GET returns 404', async () => {
    await createComponent();
    http.expectOne(`${environment.apiBaseUrl}/classrooms/${CLASSROOM_ID}`).flush(
      { error: 'not_found', message: 'no existe' },
      { status: 404, statusText: 'Not Found' },
    );
    fixture.detectChanges();
    expect(fixture.debugElement.query(By.css('[data-testid="not-found"]'))).not.toBeNull();
  });
});