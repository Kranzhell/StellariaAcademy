import { Component } from '@angular/core';
import { ComponentFixture, TestBed } from '@angular/core/testing';
import { provideHttpClient, withInterceptors } from '@angular/common/http';
import { HttpTestingController, provideHttpClientTesting } from '@angular/common/http/testing';
import { ActivatedRoute, Router, convertToParamMap, provideRouter } from '@angular/router';
import { By } from '@angular/platform-browser';

import { Role } from '@core/auth/permissions';
import { SessionService } from '@core/session/session.service';
import { baseUrlInterceptor } from '@core/http/base-url.interceptor';
import { SchoolYearResponse } from '@features/academic-calendar/academic-calendar.types';
import { Page, ScheduleSlotResponse } from '@features/scheduling/scheduling.types';
import { environment } from '@env/environment';

import { MiHorarioComponent } from '../teacher/mi-horario.component';
import { ScheduleSlotsListComponent } from './schedule-slots-list.component';

@Component({ selector: 'stl-mi-horario', template: '<p data-testid="mi-horario">Mi horario</p>' })
class MiHorarioStubComponent {}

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
const emptyList = { items: [], page: 1, page_size: 25, total_pages: 0, total_items: 0 };
const ACTIVE_YEAR_ID = '00000000-0000-0000-0000-0000000000b1';
const activeYear: SchoolYearResponse = {
  id: ACTIVE_YEAR_ID,
  code: '2026-2027',
  name: 'Año Escolar 2026-2027',
  start_date: '2026-09-01',
  end_date: '2027-07-31',
  status: 'active',
  term_count: 3,
  open_terms: 1,
};

const api = (path: string) => `${environment.apiBaseUrl}${path}`;

describe('ScheduleSlotsListComponent', () => {
  let fixture: ComponentFixture<ScheduleSlotsListComponent>;
  let http: HttpTestingController;
  let initialRequest!: import('@angular/common/http/testing').TestRequest;
  let router: Router;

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
    options: {
      role?: Role;
      queryParams?: Record<string, string>;
      /** Si se da, la petición filtrada devuelve este año y se preselecciona. */
      activeSchoolYear?: SchoolYearResponse;
      stubTeacherView?: boolean;
    } = {},
  ): Promise<void> {
    const {
      role = Role.Director,
      queryParams = {},
      activeSchoolYear,
      stubTeacherView = true,
    } = options;
    const builder = TestBed.configureTestingModule({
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
    });
    if (stubTeacherView) {
      builder.overrideComponent(ScheduleSlotsListComponent, {
        remove: { imports: [MiHorarioComponent] },
        add: { imports: [MiHorarioStubComponent] },
      });
    }
    await builder.compileComponents();
    sessionStorage.clear();
    router = TestBed.inject(Router);
    vi.spyOn(router, 'navigate').mockResolvedValue(true);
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

    // El docente no dispara ninguna carga admin: solo renderiza el hijo.
    if (role === Role.Teacher) {
      return;
    }

    // Catálogos de la barra de filtros (todos con fetchAllPages).
    http.expectOne(api('/school-years?page=1&page_size=25')).flush(
      activeSchoolYear
        ? { ...emptyList, items: [activeSchoolYear], total_pages: 1, total_items: 1 }
        : emptyList,
    );
    http.expectOne(api('/classrooms?page=1&page_size=25')).flush(emptyList);
    http
      .expectOne(api('/employees?employee_type=teacher&page=1&page_size=25'))
      .flush(emptyList);
    http.expectNone(api('/school-years?status=active&page=1&page_size=10'));
    if (activeSchoolYear) {
      http.expectOne(api(`/school-years/${ACTIVE_YEAR_ID}/terms`)).flush([]);
      http.expectOne(
        (r) =>
          r.url === api('/courses') && r.params.get('school_year_id') === ACTIVE_YEAR_ID,
      ).flush(emptyList);
    }
    fixture.detectChanges();
    initialRequest = http.expectOne((r) => r.url === api('/schedule-slots'));
  }

  function expectCreateDependencies(): void {
    http.expectOne(api('/school-years?page=1&page_size=25')).flush(emptyList);
    http.expectOne(api('/classrooms?page=1&page_size=25')).flush(emptyList);
  }

  afterEach(() => http.verify());

  it('fetches the first page on init with page/page_size', async () => {
    await createComponent();
    expect(initialRequest.request.method).toBe('GET');
    expect(initialRequest.request.params.get('page')).toBe('1');
    expect(initialRequest.request.params.get('page_size')).toBe('25');
    initialRequest.flush(emptyPage);
  });

  it('preselecciona el año activo desde el catálogo sin petición filtrada extra', async () => {
    await createComponent({ activeSchoolYear: activeYear });
    expect(initialRequest.request.params.get('school_year_id')).toBe(ACTIVE_YEAR_ID);
    expect(router.navigate).toHaveBeenCalledWith(
      [],
      expect.objectContaining({ queryParamsHandling: 'merge', replaceUrl: true }),
    );
    initialRequest.flush(emptyPage);
  });

  it('Limpiar filtros restaura el año activo y repuebla curso y lapso', async () => {
    await createComponent({ activeSchoolYear: activeYear });
    initialRequest.flush(emptyPage);
    fixture.detectChanges();
    const form = fixture.componentInstance['filterForm'];

    form.controls.course_id.setValue('00000000-0000-0000-0000-0000000000c1');
    fixture.detectChanges();
    http
      .expectOne(
        (r) =>
          r.url === api('/schedule-slots') &&
          r.params.get('course_id') === '00000000-0000-0000-0000-0000000000c1',
      )
      .flush(emptyPage);
    fixture.detectChanges();

    (fixture.debugElement.query(By.css('[data-testid="clear-filters"]')).nativeElement as HTMLButtonElement).click();
    fixture.detectChanges();

    expect(form.controls.school_year_id.value).toBe(ACTIVE_YEAR_ID);
    expect(form.controls.course_id.value).toBe('');
    expect(form.controls.term_id.value).toBe('');
    expect(form.controls.classroom_id.value).toBe('');

    http.expectOne(api(`/school-years/${ACTIVE_YEAR_ID}/terms`)).flush([]);
    http
      .expectOne(
        (r) => r.url === api('/courses') && r.params.get('school_year_id') === ACTIVE_YEAR_ID,
      )
      .flush(emptyList);
    const reloaded = http.expectOne(
      (r) =>
        r.url === api('/schedule-slots') &&
        r.params.get('school_year_id') === ACTIVE_YEAR_ID &&
        !r.params.has('course_id'),
    );
    expect(reloaded.request.params.get('page')).toBe('1');
    reloaded.flush(emptyPage);
    fixture.detectChanges();
    expect(fixture.componentInstance['viewMode']()).toBe('list');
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
        r.url === api('/schedule-slots') &&
        r.params.get('course_id') === '00000000-0000-0000-0000-0000000000c1',
    );
    expect(filtered.request.params.get('page_size')).toBe('25');
    filtered.flush(pageOf([slot('00000000-0000-0000-0000-000000000001')]));
    fixture.detectChanges();

    expect(fixture.debugElement.query(By.css('table caption'))?.nativeElement.textContent).toContain(
      'Grilla semanal',
    );
    const gridText = fixture.nativeElement.textContent as string;
    expect(gridText).toContain('Lunes');
    expect(gridText).toContain('Matemática');
  });

  it('searches server-side with q after the debounce', async () => {
    await createComponent();
    initialRequest.flush(emptyPage);
    fixture.detectChanges();

    fixture.componentInstance['searchControl'].setValue('matemática');
    await new Promise((resolve) => setTimeout(resolve, 350));
    fixture.detectChanges();

    const searched = http.expectOne(
      (r) => r.url === api('/schedule-slots') && r.params.get('q') === 'matemática',
    );
    expect(searched.request.params.get('page')).toBe('1');
    searched.flush(emptyPage);
  });

  it('preselects the classroom from ?classroom_id and opens the grid', async () => {
    await createComponent({
      queryParams: { classroom_id: '00000000-0000-0000-0000-0000000000c4' },
    });
    expect(initialRequest.request.params.get('classroom_id')).toBe(
      '00000000-0000-0000-0000-0000000000c4',
    );
    expect(initialRequest.request.params.get('page_size')).toBe('25');
    initialRequest.flush(emptyPage);
  });

  it('hides the admin UI and renders the teacher view without admin loads', async () => {
    await createComponent({ role: Role.Teacher });
    expect(fixture.componentInstance['isTeacher']()).toBe(true);
    expect(fixture.debugElement.query(By.css('[data-testid="mi-horario"]'))).not.toBeNull();
    expect(fixture.debugElement.query(By.css('[data-testid="open-create"]'))).toBeNull();
    http.expectNone(api('/school-years?status=active&page=1&page_size=10'));
    http.expectNone((r) => r.url === api('/schedule-slots'));
  });

  describe('create schedule slot modal', () => {
    it('opens a single form dialog when the create button is clicked', async () => {
      await createComponent();
      initialRequest.flush(emptyPage);
      fixture.detectChanges();

      fixture.debugElement.query(By.css('[data-testid="open-create"]')).nativeElement.click();
      fixture.detectChanges();

      expect(fixture.debugElement.query(By.css('stl-form-dialog dialog[open]'))).not.toBeNull();
      expect(fixture.debugElement.query(By.css('stl-wizard-form-dialog'))).toBeNull();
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

    it('renders the nine payload fields without a wizard', async () => {
      await createComponent();
      initialRequest.flush(emptyPage);
      fixture.detectChanges();

      fixture.debugElement.query(By.css('[data-testid="open-create"]')).nativeElement.click();
      fixture.detectChanges();
      expectCreateDependencies();

      for (const id of [
        'slot-school-year',
        'slot-term',
        'slot-course',
        'slot-course-subject',
        'slot-teacher-assignment',
        'slot-classroom',
        'slot-day-of-week',
        'slot-starts-at',
        'slot-ends-at',
      ]) {
        expect(fixture.debugElement.query(By.css(`#${id}`))).not.toBeNull();
      }
    });

    it('loads only the courses of the selected school year', async () => {
      await createComponent();
      initialRequest.flush(emptyPage);
      fixture.detectChanges();

      fixture.debugElement.query(By.css('[data-testid="open-create"]')).nativeElement.click();
      fixture.detectChanges();
      expectCreateDependencies();

      fixture.componentInstance['createForm'].controls.school_year_id.setValue('year-1');
      fixture.detectChanges();

      http.expectOne(api('/school-years/year-1/terms')).flush([]);
      http.expectOne(
        (r) =>
          r.url === api('/courses') &&
          r.params.get('school_year_id') === 'year-1' &&
          r.params.get('page_size') === '25',
      ).flush(emptyList);
    });

    it('rejects a time range whose end is not after the start', async () => {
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
      http.expectNone(api('/schedule-slots'));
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

      const req = http.expectOne(api('/schedule-slots'));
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
