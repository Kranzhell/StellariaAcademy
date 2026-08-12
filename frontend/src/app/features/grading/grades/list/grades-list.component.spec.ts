import { ComponentFixture, TestBed } from '@angular/core/testing';
import { provideHttpClient, withInterceptors } from '@angular/common/http';
import { HttpTestingController, provideHttpClientTesting } from '@angular/common/http/testing';
import { provideRouter } from '@angular/router';
import { By } from '@angular/platform-browser';

import { baseUrlInterceptor } from '@core/http/base-url.interceptor';
import { GradeResponse, Page } from '@features/grading/grading.types';
import { environment } from '@env/environment';

import { GradesListComponent } from './grades-list.component';

const grade = (id: string, via_homeroom_view: boolean): GradeResponse => ({
  id,
  enrollment_id: '00000000-0000-0000-0000-000000000010',
  course_subject_id: '00000000-0000-0000-0000-000000000020',
  evaluation_id: '00000000-0000-0000-0000-000000000030',
  graded_by_employee_id: null,
  quantitative_grade: '15.50',
  qualitative_grade: 'B',
  observation: null,
  graded_at: '2026-08-12T00:00:00Z',
  voided_at: null,
  voided_by_employee_id: null,
  void_reason: null,
  supersedes_grade_id: null,
  evaluation: { id: '00000000-0000-0000-0000-000000000030', title: 'Examen 1', evaluation_number: 1 },
  via_homeroom_view,
});

const emptyPage: Page<GradeResponse> = { items: [], next_cursor: null };

describe('GradesListComponent', () => {
  let fixture: ComponentFixture<GradesListComponent>;
  let http: HttpTestingController;
  let initialRequest: import('@angular/common/http/testing').TestRequest;

  async function createComponent(): Promise<void> {
    await TestBed.configureTestingModule({
      imports: [GradesListComponent],
      providers: [
        provideHttpClient(withInterceptors([baseUrlInterceptor])),
        provideHttpClientTesting(),
        provideRouter([]),
      ],
    }).compileComponents();
    fixture = TestBed.createComponent(GradesListComponent);
    http = TestBed.inject(HttpTestingController);
    fixture.detectChanges();
    initialRequest = http.expectOne(`${environment.apiBaseUrl}/grades`);
  }

  afterEach(() => http.verify());

  it('fetches the first page on init without query params', async () => {
    await createComponent();
    expect(initialRequest.request.method).toBe('GET');
    initialRequest.flush(emptyPage);
  });

  it('shows an empty state when no grades are returned', async () => {
    await createComponent();
    initialRequest.flush(emptyPage);
    fixture.detectChanges();
    expect(fixture.debugElement.query(By.css('[data-testid="empty"]'))).not.toBeNull();
  });

  it('renders one card per grade with link to the detail', async () => {
    await createComponent();
    initialRequest.flush({
      items: [grade('00000000-0000-0000-0000-000000000001', false)],
      next_cursor: null,
    });
    fixture.detectChanges();
    const cards = fixture.debugElement.queryAll(By.css('a[href*="/grading/grades/"]'));
    expect(cards.length).toBe(1);
    expect(cards[0].nativeElement.textContent).toContain('Examen 1');
  });

  it('shows the homeroom-view badge when grade.via_homeroom_view is true', async () => {
    await createComponent();
    initialRequest.flush({
      items: [grade('00000000-0000-0000-0000-000000000001', true)],
      next_cursor: null,
    });
    fixture.detectChanges();
    const badges = fixture.debugElement.queryAll(By.css('[data-testid="homeroom-badge"]'));
    expect(badges.length).toBe(1);
  });

  it('hides the homeroom-view badge when grade.via_homeroom_view is false', async () => {
    await createComponent();
    initialRequest.flush({
      items: [grade('00000000-0000-0000-0000-000000000001', false)],
      next_cursor: null,
    });
    fixture.detectChanges();
    const badges = fixture.debugElement.queryAll(By.css('[data-testid="homeroom-badge"]'));
    expect(badges.length).toBe(0);
  });

  it('shows a Load more button when next_cursor is non-null', async () => {
    await createComponent();
    initialRequest.flush({
      items: [grade('00000000-0000-0000-0000-000000000001', false)],
      next_cursor: 'opaque-token',
    });
    fixture.detectChanges();
    expect(fixture.debugElement.query(By.css('[data-testid="load-more"]'))).not.toBeNull();
  });
});
