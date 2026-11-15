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
});

function pageOf(
  items: TeacherAssignmentResponse[],
  page = 1,
  totalPages = 1,
): Page<TeacherAssignmentResponse> {
  return {
    items,
    page,
    page_size: 25,
    total_pages: totalPages,
    total_items: items.length,
  };
}

const emptyPage = pageOf([]);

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

  it('fetches the first page on init with page/page_size', async () => {
    await createComponent();
    const req = http.expectOne(`${environment.apiBaseUrl}/teacher-assignments?page=1&page_size=25`);
    expect(req.request.method).toBe('GET');
    expect(req.request.params.get('page')).toBe('1');
    expect(req.request.params.get('page_size')).toBe('25');
    req.flush(emptyPage);
  });

  it('shows an empty state when no assignments are returned', async () => {
    await createComponent();
    http.expectOne(`${environment.apiBaseUrl}/teacher-assignments?page=1&page_size=25`).flush(emptyPage);
    fixture.detectChanges();
    expect(fixture.debugElement.query(By.css('[data-testid="empty"]'))).not.toBeNull();
  });

  it('renders one card per assignment with link to the detail', async () => {
    await createComponent();
    http.expectOne(`${environment.apiBaseUrl}/teacher-assignments?page=1&page_size=25`).flush(
      pageOf([ta('00000000-0000-0000-0000-000000000001')]),
    );
    fixture.detectChanges();
    const cards = fixture.debugElement.queryAll(
      By.css('a[href*="/enrollment/teacher-assignments/"]'),
    );
    expect(cards.length).toBe(1);
    expect(cards[0].nativeElement.textContent).toContain('Principal');
  });

  it('shows a Load more button when total_pages is greater than page', async () => {
    await createComponent();
    http.expectOne(`${environment.apiBaseUrl}/teacher-assignments?page=1&page_size=25`).flush(
      pageOf([ta('00000000-0000-0000-0000-000000000001')], 1, 2),
    );
    fixture.detectChanges();
    expect(fixture.debugElement.query(By.css('[data-testid="load-more"]'))).not.toBeNull();
  });

  it('renders teacher, subject and course names instead of raw ids', async () => {
    await createComponent();
    http.expectOne(`${environment.apiBaseUrl}/teacher-assignments?page=1&page_size=25`).flush(
      pageOf([ta('00000000-0000-0000-0000-000000000001')]),
    );
    fixture.detectChanges();
    const text = fixture.nativeElement.textContent as string;
    expect(text).toContain('Lovelace, Ada');
    expect(text).toContain('Física · 3.er Año · Sección A');
  });

  it('filters by the Spanish role label', async () => {
    await createComponent();
    http.expectOne(`${environment.apiBaseUrl}/teacher-assignments?page=1&page_size=25`).flush(
      pageOf([ta('00000000-0000-0000-0000-000000000001')]),
    );
    fixture.detectChanges();

    fixture.componentInstance['searchControl'].setValue('principal');
    fixture.detectChanges();

    const cards = fixture.debugElement.queryAll(
      By.css('a[href*="/enrollment/teacher-assignments/"]'),
    );
    expect(cards.length).toBe(1);
    expect(fixture.debugElement.query(By.css('[data-testid="no-matches"]'))).toBeNull();
  });
});