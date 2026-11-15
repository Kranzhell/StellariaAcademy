import { ComponentFixture, TestBed } from '@angular/core/testing';
import { provideHttpClient, withInterceptors } from '@angular/common/http';
import { HttpTestingController, provideHttpClientTesting } from '@angular/common/http/testing';
import { ActivatedRoute, convertToParamMap, provideRouter } from '@angular/router';
import { By } from '@angular/platform-browser';

import { Role } from '@core/auth/permissions';
import { SessionService } from '@core/session/session.service';
import { baseUrlInterceptor } from '@core/http/base-url.interceptor';
import { Page, ScheduleSlotResponse } from '@features/scheduling/scheduling.types';
import { environment } from '@env/environment';

import { ScheduleSlotsListComponent } from './schedule-slots-list.component';

const slot = (id: string): ScheduleSlotResponse => ({
  id,
  school_year_id: '00000000-0000-0000-0000-0000000000b1',
  term_id: null,
  course_id: '00000000-0000-0000-0000-0000000000c1',
  course_subject_id: '00000000-0000-0000-0000-0000000000c2',
  teacher_assignment_id: '00000000-0000-0000-0000-0000000000c3',
  teacher_employee_id: '00000000-0000-0000-0000-0000000000c7',
  classroom_id: '00000000-0000-0000-0000-0000000000c4',
  day_of_week: 1,
  starts_at: '08:00:00',
  ends_at: '09:00:00',
  created_at: '2026-08-12T00:00:00Z',
  updated_at: '2026-08-12T00:00:00Z',
  school_year: { id: '00000000-0000-0000-0000-0000000000b1', code: '2026', name: 'Año 2026' },
  term: null,
  course: {
    id: '00000000-0000-0000-0000-0000000000c1',
    section: 'A',
    school_year_id: '00000000-0000-0000-0000-0000000000b1',
    academic_level_id: '00000000-0000-0000-0000-0000000000c5',
    academic_level_name: '3.er Año',
    school_year_name: 'Año 2026',
  },
  course_subject: {
    id: '00000000-0000-0000-0000-0000000000c2',
    course_id: '00000000-0000-0000-0000-0000000000c1',
    subject_id: '00000000-0000-0000-0000-0000000000c6',
    subject_name: 'Matemática',
  },
  teacher_assignment: {
    id: '00000000-0000-0000-0000-0000000000c3',
    course_subject_id: '00000000-0000-0000-0000-0000000000c2',
    employee_id: '00000000-0000-0000-0000-0000000000c7',
    role: 'primary',
    status: 'active',
    first_names: 'Ada',
    last_names: 'Lovelace',
  },
  classroom: { id: '00000000-0000-0000-0000-0000000000c4', code: 'AULA-1', name: 'Aula 101' },
});

function pageOf(
  items: ScheduleSlotResponse[],
  page = 1,
  totalPages = 1,
): Page<ScheduleSlotResponse> {
  return {
    items,
    page,
    page_size: 25,
    total_pages: totalPages,
    total_items: items.length,
  };
}

const emptyPage = pageOf([]);
const emptyList = { items: [], page: 1, page_size: 100, total_pages: 0, total_items: 0 };

describe('ScheduleSlotsListComponent', () => {
  let fixture: ComponentFixture<ScheduleSlotsListComponent>;
  let http: HttpTestingController;
  let initialRequest: import('@angular/common/http/testing').TestRequest;

  beforeAll(() => {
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

  async function createComponent(
    options: { role?: Role; queryParams?: Record<string, string> } = {},
  ): Promise<void> {
    const { role = Role.Director, queryParams = {} } = options;
    await TestBed.configureTestingModule({
      imports: [ScheduleSlotsListComponent],
      providers: [
        provideHttpClient(withInterceptors([baseUrlInterceptor])),
        provideHttpClientTesting(),
        provideRouter([]),
        {
          provide: ActivatedRoute,
          useValue: { snapshot: { queryParamMap: convertToParamMap(queryParams) } },
        },
      ],
    }).compileComponents();
    sessionStorage.clear();
    TestBed.inject(SessionService).start({
      token: 'jwt-test',
      username: 'director',
      expires_at: '2030-01-01T00:00:00Z',
      user_id: '00000000-0000-0000-0000-000000000001',
      employee_id: null,
      email: `${role}@example.com`,
      role,
    });
    fixture = TestBed.createComponent(ScheduleSlotsListComponent);
    http = TestBed.inject(HttpTestingController);
    fixture.detectChanges();

    // Dependencias de la barra de filtros.
    http
      .expectOne(`${environment.apiBaseUrl}/school-years?page=1&page_size=50`)
      .flush(emptyList);
    http
      .expectOne(`${environment.apiBaseUrl}/classrooms?page=1&page_size=100`)
      .flush(emptyList);
    if (role !== Role.Teacher) {
      http
        .expectOne(`${environment.apiBaseUrl}/employees?employee_type=teacher&page=1&page_size=100`)
        .flush(emptyList);
    }
    fixture.detectChanges();
    initialRequest = http.expectOne((r) => r.url === `${environment.apiBaseUrl}/schedule-slots`);
  }

  function expectCreateDependencies(): void {
    http
      .expectOne(`${environment.apiBaseUrl}/school-years?page=1&page_size=50`)
      .flush(emptyList);
    http
      .expectOne(`${environment.apiBaseUrl}/classrooms?page=1&page_size=100`)
      .flush(emptyList);
  }

  afterEach(() => http.verify());

  it('fetches the first page on init with page/page_size', async () => {
    await createComponent();
    expect(initialRequest.request.method).toBe('GET');
    expect(initialRequest.request.params.get('page')).toBe('1');
    expect(initialRequest.request.params.get('page_size')).toBe('25');
    initialRequest.flush(emptyPage);
  });

  it('shows an empty state when no slots are returned', async () => {
    await createComponent();
    initialRequest.flush(emptyPage);
    fixture.detectChanges();
    expect(fixture.debugElement.query(By.css('[data-testid="empty"]'))).not.toBeNull();
  });

  it('renders one card per slot with subject, course, teacher and weekday label', async () => {
    await createComponent();
    initialRequest.flush(pageOf([slot('00000000-0000-0000-0000-000000000001')]));
    fixture.detectChanges();
    const cards = fixture.debugElement.queryAll(
      By.css('a[href*="/scheduling/schedule-slots/"]'),
    );
    expect(cards.length).toBe(1);
    const text = cards[0].nativeElement.textContent as string;
    expect(text).toContain('Matemática');
    expect(text).toContain('3.er Año · Sección A');
    expect(text).toContain('Lovelace, Ada');
    expect(text).toContain('AULA-1');
    expect(text).toContain('Lunes');
    expect(text).toContain('08:00–09:00');
  });

  it('shows a Load more button when total_pages is greater than page', async () => {
    await createComponent();
    initialRequest.flush(pageOf([slot('00000000-0000-0000-0000-000000000001')], 1, 2));
    fixture.detectChanges();
    expect(fixture.debugElement.query(By.css('[data-testid="load-more"]'))).not.toBeNull();
  });

  it('filters server-side by course and switches to the weekly grid', async () => {
    await createComponent();
    initialRequest.flush(emptyPage);
    fixture.detectChanges();

    fixture.componentInstance['filterForm'].controls.course_id.setValue(
      '00000000-0000-0000-0000-0000000000c1',
    );
    fixture.detectChanges();

    const filtered = http.expectOne(
      (r) =>
        r.url === `${environment.apiBaseUrl}/schedule-slots` &&
        r.params.get('course_id') === '00000000-0000-0000-0000-0000000000c1',
    );
    expect(filtered.request.params.get('page_size')).toBe('100');
    filtered.flush(pageOf([slot('00000000-0000-0000-0000-000000000001')]));
    fixture.detectChanges();

    expect(fixture.debugElement.query(By.css('table caption'))?.nativeElement.textContent).toContain(
      'Grilla semanal',
    );
    const gridText = fixture.nativeElement.textContent as string;
    expect(gridText).toContain('Lunes');
    expect(gridText).toContain('Matemática');
  });

  it('preselects the classroom from ?classroom_id and opens the grid', async () => {
    await createComponent({
      queryParams: { classroom_id: '00000000-0000-0000-0000-0000000000c4' },
    });
    expect(initialRequest.request.params.get('classroom_id')).toBe(
      '00000000-0000-0000-0000-0000000000c4',
    );
    expect(initialRequest.request.params.get('page_size')).toBe('100');
    initialRequest.flush(emptyPage);
  });

  it('hides the teacher filter for roles without EmployeeRead', async () => {
    await createComponent({ role: Role.Teacher });
    initialRequest.flush(emptyPage);
    fixture.detectChanges();
    expect(fixture.debugElement.query(By.css('#filter-teacher'))).toBeNull();
  });

  describe('create schedule slot modal', () => {
    it('opens the dialog when the create button is clicked', async () => {
      await createComponent();
      initialRequest.flush(emptyPage);
      fixture.detectChanges();

      fixture.debugElement.query(By.css('[data-testid="open-create"]')).nativeElement.click();
      fixture.detectChanges();

      const dialog = fixture.debugElement.query(By.css('dialog[open]'));
      expect(dialog).not.toBeNull();
      expectCreateDependencies();
    });

    it('loads school_years, courses and classrooms on create dialog open', async () => {
      await createComponent();
      initialRequest.flush(emptyPage);
      fixture.detectChanges();

      fixture.debugElement.query(By.css('[data-testid="open-create"]')).nativeElement.click();
      fixture.detectChanges();

      expectCreateDependencies();
    });

    it('blocks advancement at step 0 when required fields are empty', async () => {
      await createComponent();
      initialRequest.flush(emptyPage);
      fixture.detectChanges();

      fixture.debugElement.query(By.css('[data-testid="open-create"]')).nativeElement.click();
      fixture.detectChanges();
      expectCreateDependencies();

      fixture.debugElement.query(By.css('[data-testid="wizard-next"]')).nativeElement.click();
      fixture.detectChanges();

      const component = fixture.componentInstance as ScheduleSlotsListComponent;
      expect(component['currentStep']()).toBe(0);
      expect(component['createForm'].controls.school_year_id.touched).toBe(true);
    });

    it('Atrás is disabled on step 0', async () => {
      await createComponent();
      initialRequest.flush(emptyPage);
      fixture.detectChanges();

      fixture.debugElement.query(By.css('[data-testid="open-create"]')).nativeElement.click();
      fixture.detectChanges();
      expectCreateDependencies();

      const prev = fixture.debugElement.query(By.css('[data-testid="wizard-prev"]'))
        .nativeElement as HTMLButtonElement;
      expect(prev.disabled).toBe(true);
    });

    it('loads only the courses of the selected school year', async () => {
      await createComponent();
      initialRequest.flush(emptyPage);
      fixture.detectChanges();

      fixture.debugElement.query(By.css('[data-testid="open-create"]')).nativeElement.click();
      fixture.detectChanges();
      expectCreateDependencies();

      const component = fixture.componentInstance;
      component['createForm'].controls.school_year_id.setValue('year-1');
      fixture.detectChanges();

      http
        .expectOne(`${environment.apiBaseUrl}/school-years/year-1/terms`)
        .flush([]);
      const courses = http.expectOne(
        (r) =>
          r.url === `${environment.apiBaseUrl}/courses` &&
          r.params.get('school_year_id') === 'year-1',
      );
      courses.flush(emptyList);
    });

    it('rejects a time range whose end is not after the start', async () => {
      await createComponent();
      initialRequest.flush(emptyPage);
      fixture.detectChanges();

      fixture.debugElement.query(By.css('[data-testid="open-create"]')).nativeElement.click();
      fixture.detectChanges();
      expectCreateDependencies();

      const component = fixture.componentInstance;
      component['currentStep'].set(2);
      component['createForm'].patchValue(
        {
          school_year_id: 'year-1',
          course_id: 'course-1',
          course_subject_id: 'cs-1',
          teacher_assignment_id: 'ta-1',
          starts_at: '10:00',
          ends_at: '09:00',
        },
        { emitEvent: false },
      );
      fixture.detectChanges();

      component['submitCreate']();
      fixture.detectChanges();

      expect(component['timeRangeError']()).toContain('posterior');
      http.expectNone(`${environment.apiBaseUrl}/schedule-slots`);
    });

    it('normalizes the times to HH:MM:SS when creating', async () => {
      await createComponent();
      initialRequest.flush(emptyPage);
      fixture.detectChanges();

      fixture.debugElement.query(By.css('[data-testid="open-create"]')).nativeElement.click();
      fixture.detectChanges();
      expectCreateDependencies();

      const component = fixture.componentInstance;
      component['createForm'].patchValue(
        {
          school_year_id: 'year-1',
          term_id: '',
          course_id: 'course-1',
          course_subject_id: 'cs-1',
          teacher_assignment_id: 'ta-1',
          classroom_id: '',
          day_of_week: '1',
          starts_at: '08:00',
          ends_at: '09:30',
        },
        { emitEvent: false },
      );

      component['submitCreate']();
      fixture.detectChanges();

      const req = http.expectOne(`${environment.apiBaseUrl}/schedule-slots`);
      expect(req.request.method).toBe('POST');
      expect(req.request.body).toEqual({
        term_id: undefined,
        course_id: 'course-1',
        course_subject_id: 'cs-1',
        teacher_assignment_id: 'ta-1',
        classroom_id: undefined,
        day_of_week: 1,
        starts_at: '08:00:00',
        ends_at: '09:30:00',
      });
      req.flush(slot('00000000-0000-0000-0000-000000000009'));
    });
  });
});
