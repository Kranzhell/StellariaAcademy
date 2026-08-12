import { ComponentFixture, TestBed } from '@angular/core/testing';
import { provideHttpClient, withInterceptors } from '@angular/common/http';
import { HttpTestingController, provideHttpClientTesting } from '@angular/common/http/testing';
import { provideRouter } from '@angular/router';
import { By } from '@angular/platform-browser';

import { baseUrlInterceptor } from '@core/http/base-url.interceptor';
import { Page, TeacherAssignmentResponse } from '@features/enrollment/enrollment.types';
import { environment } from '@env/environment';

import { TeacherAssignmentsListComponent } from './teacher-assignments-list.component';

const ta = (id: string): TeacherAssignmentResponse => ({
  id,
  course_subject_id: '00000000-0000-0000-0000-0000000000c1',
  employee_id: '00000000-0000-0000-0000-0000000000c2',
  role: 'primary',
  status: 'active',
  valid_from: '2026-01-01',
  valid_until: null,
  workload_percentage: '100.00',
  created_at: '2026-08-12T00:00:00Z',
  updated_at: '2026-08-12T00:00:00Z',
  course_subject: {
    id: '00000000-0000-0000-0000-0000000000c1',
    course_id: '00000000-0000-0000-0000-0000000000c3',
    subject_id: '00000000-0000-0000-0000-0000000000c4',
  },
  employee: {
    id: '00000000-0000-0000-0000-0000000000c2',
    employee_code: 'EMP-1',
    employee_type: 'teacher',
  },
});

const emptyPage: Page<TeacherAssignmentResponse> = { items: [], next_cursor: null };

describe('TeacherAssignmentsListComponent', () => {
  let fixture: ComponentFixture<TeacherAssignmentsListComponent>;
  let http: HttpTestingController;

  async function createComponent(): Promise<void> {
    await TestBed.configureTestingModule({
      imports: [TeacherAssignmentsListComponent],
      providers: [
        provideHttpClient(withInterceptors([baseUrlInterceptor])),
        provideHttpClientTesting(),
        provideRouter([]),
      ],
    }).compileComponents();
    fixture = TestBed.createComponent(TeacherAssignmentsListComponent);
    http = TestBed.inject(HttpTestingController);
    fixture.detectChanges();
  }

  afterEach(() => http.verify());

  it('fetches the first page on init without query params', async () => {
    await createComponent();
    const req = http.expectOne(`${environment.apiBaseUrl}/teacher-assignments`);
    expect(req.request.method).toBe('GET');
    req.flush(emptyPage);
  });

  it('shows an empty state when no assignments are returned', async () => {
    await createComponent();
    http.expectOne(`${environment.apiBaseUrl}/teacher-assignments`).flush(emptyPage);
    fixture.detectChanges();
    expect(fixture.debugElement.query(By.css('[data-testid="empty"]'))).not.toBeNull();
  });

  it('renders one card per assignment with link to the detail', async () => {
    await createComponent();
    http.expectOne(`${environment.apiBaseUrl}/teacher-assignments`).flush({
      items: [ta('00000000-0000-0000-0000-000000000001')],
      next_cursor: null,
    });
    fixture.detectChanges();
    const cards = fixture.debugElement.queryAll(
      By.css('a[href*="/enrollment/teacher-assignments/"]'),
    );
    expect(cards.length).toBe(1);
    expect(cards[0].nativeElement.textContent).toContain('Principal');
  });

  it('shows a Load more button when next_cursor is non-null', async () => {
    await createComponent();
    http.expectOne(`${environment.apiBaseUrl}/teacher-assignments`).flush({
      items: [ta('00000000-0000-0000-0000-000000000001')],
      next_cursor: 'opaque-token',
    });
    fixture.detectChanges();
    expect(fixture.debugElement.query(By.css('[data-testid="load-more"]'))).not.toBeNull();
  });
});