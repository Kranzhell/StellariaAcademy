import { ComponentFixture, TestBed } from '@angular/core/testing';
import { provideHttpClient, withInterceptors } from '@angular/common/http';
import { HttpTestingController, provideHttpClientTesting } from '@angular/common/http/testing';
import { provideRouter } from '@angular/router';
import { By } from '@angular/platform-browser';

import { baseUrlInterceptor } from '@core/http/base-url.interceptor';
import { CourseResponse, Page } from '@features/enrollment/enrollment.types';
import { environment } from '@env/environment';

import { CourseDetailComponent } from './course-detail.component';

const COURSE_ID = '00000000-0000-0000-0000-0000000000a1';
const course: CourseResponse = {
  id: COURSE_ID,
  school_year_id: '00000000-0000-0000-0000-0000000000b1',
  academic_level_id: '00000000-0000-0000-0000-0000000000b2',
  section: 'A',
  homeroom_teacher_id: null,
  homeroom_teacher: null,
  max_capacity: 30,
  grading_regime: 'quantitative_1_20',
  school_year: { id: '00000000-0000-0000-0000-0000000000b1', code: '2026', name: 'Año 2026' },
  academic_level: {
    id: '00000000-0000-0000-0000-0000000000b2',
    level_number: 1,
    name: '1er nivel',
    stage: 'high_school',
    grading_regime: 'quantitative_1_20',
  },
};

const emptyCourseSubjects: Page<unknown> = {
  items: [],
  page: 1,
  page_size: 25,
  total_pages: 1,
  total_items: 0,
};

describe('CourseDetailComponent', () => {
  let fixture: ComponentFixture<CourseDetailComponent>;
  let http: HttpTestingController;

  async function createComponent(): Promise<void> {
    await TestBed.configureTestingModule({
      imports: [CourseDetailComponent],
      providers: [
        provideHttpClient(withInterceptors([baseUrlInterceptor])),
        provideHttpClientTesting(),
        provideRouter([]),
      ],
    }).compileComponents();
    fixture = TestBed.createComponent(CourseDetailComponent);
    fixture.componentRef.setInput('id', COURSE_ID);
    http = TestBed.inject(HttpTestingController);
    fixture.detectChanges();
  }

  afterEach(() => http.verify());

  it('fetches the course and its course_subjects on load', async () => {
    await createComponent();
    const courseReq = http.expectOne(`${environment.apiBaseUrl}/courses/${COURSE_ID}`);
    expect(courseReq.request.method).toBe('GET');
    courseReq.flush(course);
    const csReq = http.expectOne(
      `${environment.apiBaseUrl}/courses/${COURSE_ID}/subjects`,
    );
    csReq.flush(emptyCourseSubjects);
  });

  it('renders the course section and year-school label', async () => {
    await createComponent();
    http.expectOne(`${environment.apiBaseUrl}/courses/${COURSE_ID}`).flush(course);
    http
      .expectOne(`${environment.apiBaseUrl}/courses/${COURSE_ID}/subjects`)
      .flush(emptyCourseSubjects);
    fixture.detectChanges();
    expect(fixture.nativeElement.textContent).toContain('Sección A');
    expect(fixture.nativeElement.textContent).toContain('Año 2026');
  });

  it('shows a not-found state when GET returns 404', async () => {
    await createComponent();
    http.expectOne(`${environment.apiBaseUrl}/courses/${COURSE_ID}`).flush(
      { error: 'not_found', message: 'no existe' },
      { status: 404, statusText: 'Not Found' },
    );
    fixture.detectChanges();
    expect(fixture.debugElement.query(By.css('[data-testid="not-found"]'))).not.toBeNull();
  });
});