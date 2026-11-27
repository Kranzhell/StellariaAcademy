import { Component } from '@angular/core';
import { ComponentFixture, TestBed } from '@angular/core/testing';
import { provideHttpClient, withInterceptors } from '@angular/common/http';
import { HttpTestingController, provideHttpClientTesting, TestRequest } from '@angular/common/http/testing';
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
});

const pageOf = (items: ScheduleSlotResponse[]): Page<ScheduleSlotResponse> => ({
  items,
  page: 1,
  page_size: 25,
  total_pages: 1,
  total_items: items.length,
});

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
const COURSE_A = '00000000-0000-0000-0000-0000000000c1';
const COURSE_B = '00000000-0000-0000-0000-0000000000c8';

const courseSubject = (id: string, courseId: string, name: string) => ({
  id,
  course_id: courseId,
  subject_id: '00000000-0000-0000-0000-0000000000c6',
  weekly_hours: 4,
  report_card_order: 1,
  grading_regime: 'qualitative_primary',
  subject: { code: 'MAT', name, is_specialty: false },
});

const activeAssignment = {
  id: '00000000-0000-0000-0000-0000000000c3',
  course_subject_id: '00000000-0000-0000-0000-0000000000c2',
  employee_id: '00000000-0000-0000-0000-0000000000c7',
  role: 'primary',
  status: 'active',
  valid_from: null,
  valid_until: null,
  workload_percentage: '100.00',
  course_subject: null,
  employee: {
    id: '00000000-0000-0000-0000-0000000000c7',
    employee_code: 'DOC-1',
    employee_type: 'teacher',
    first_names: 'Ada',
    last_names: 'Lovelace',
  },
};

describe('ScheduleSlotsListComponent', () => {
  let fixture: ComponentFixture<ScheduleSlotsListComponent>;
  let http: HttpTestingController;
  let initialRequest!: TestRequest;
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
    options: { role?: Role; queryParams?: Record<string, string> } = {},
  ): Promise<void> {
    const { role = Role.Director, queryParams = {} } = options;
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
    builder.overrideComponent(ScheduleSlotsListComponent, {
      remove: { imports: [MiHorarioComponent] },
      add: { imports: [MiHorarioStubComponent] },
    });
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

    if (role === Role.Teacher) {
      return;
    }

    http.expectOne(api('/school-years?page=1&page_size=25')).flush({
      ...emptyList,
      items: [activeYear],
      total_pages: 1,
      total_items: 1,
    });
    http
      .expectOne(
        (r) => r.url === api('/courses') && r.params.get('school_year_id') === ACTIVE_YEAR_ID,
      )
      .flush(emptyList);
    fixture.detectChanges();
    initialRequest = http.expectOne((r) => r.url === api('/schedule-slots'));
  }

  function openCreate(): void {
    fixture.debugElement.query(By.css('[data-testid="open-create"]')).nativeElement.click();
    fixture.detectChanges();
    http
      .expectOne(
        (r) => r.url === api('/courses') && r.params.get('school_year_id') === ACTIVE_YEAR_ID,
      )
      .flush(emptyList);
    fixture.detectChanges();
  }

  afterEach(() => http.verify());

  it('fetches the first page with page/page_size', async () => {
    await createComponent();
    expect(initialRequest.request.method).toBe('GET');
    expect(initialRequest.request.params.get('page')).toBe('1');
    expect(initialRequest.request.params.get('page_size')).toBe('25');
    initialRequest.flush(emptyPage);
  });

  it('hides the admin UI and renders the teacher view without admin loads', async () => {
    await createComponent({ role: Role.Teacher });
    expect(fixture.componentInstance['isTeacher']()).toBe(true);
    expect(fixture.debugElement.query(By.css('[data-testid="mi-horario"]'))).not.toBeNull();
    expect(fixture.debugElement.query(By.css('[data-testid="open-create"]'))).toBeNull();
    http.expectNone((r) => r.url === api('/schedule-slots'));
  });

  it('restores the course filter from ?course_id and opens the grid', async () => {
    await createComponent({ queryParams: { course_id: '00000000-0000-0000-0000-0000000000c1' } });
    expect(initialRequest.request.params.get('course_id')).toBe(
      '00000000-0000-0000-0000-0000000000c1',
    );
    expect(fixture.componentInstance['viewMode']()).toBe('grid');
    initialRequest.flush(emptyPage);
  });

  it('shows only four fields when a course is already selected', async () => {
    await createComponent({ queryParams: { course_id: '00000000-0000-0000-0000-0000000000c1' } });
    initialRequest.flush(emptyPage);
    fixture.detectChanges();
    openCreate();
    http
      .expectOne((r) => r.url === api('/courses/00000000-0000-0000-0000-0000000000c1/subjects'))
      .flush(emptyList);
    fixture.detectChanges();

    expect(fixture.debugElement.query(By.css('#slot-course'))).toBeNull();
    for (const id of ['slot-course-subject', 'slot-day-of-week', 'slot-starts-at', 'slot-ends-at']) {
      expect(fixture.debugElement.query(By.css(`#${id}`))).not.toBeNull();
    }
  });

  it('offers the course selector when the filter is on Todos', async () => {
    await createComponent();
    initialRequest.flush(emptyPage);
    fixture.detectChanges();
    openCreate();
    expect(fixture.debugElement.query(By.css('#slot-course'))).not.toBeNull();
  });

  it('shows the assigned teacher and blocks the POST when there is none', async () => {
    await createComponent({ queryParams: { course_id: '00000000-0000-0000-0000-0000000000c1' } });
    initialRequest.flush(emptyPage);
    fixture.detectChanges();
    openCreate();
    const subjectRequest = http.expectOne(
      (r) => r.url === api('/courses/00000000-0000-0000-0000-0000000000c1/subjects'),
    );
    subjectRequest.flush({
      ...emptyList,
      items: [
        {
          id: '00000000-0000-0000-0000-0000000000c2',
          course_id: '00000000-0000-0000-0000-0000000000c1',
          subject_id: '00000000-0000-0000-0000-0000000000c6',
          subject_name: 'Matemática',
        },
      ],
      total_items: 1,
    });
    fixture.detectChanges();

    const component = fixture.componentInstance;
    component['createForm'].controls.course_subject_id.setValue(
      '00000000-0000-0000-0000-0000000000c2',
    );
    const assignments = http.expectOne((r) => r.url === api('/teacher-assignments'));
    assignments.flush({ ...emptyList, items: [activeAssignment], total_items: 1 });
    fixture.detectChanges();
    expect(fixture.debugElement.query(By.css('[data-testid="assigned-teacher"]')).nativeElement.textContent).toContain(
      'Lovelace, Ada',
    );

    // Sin asignación activa: aviso inline y ningún POST.
    component['createForm'].controls.course_subject_id.setValue(
      '00000000-0000-0000-0000-0000000000c2',
    );
    const none = http.expectOne((r) => r.url === api('/teacher-assignments'));
    none.flush(emptyList);
    fixture.detectChanges();
    expect(fixture.debugElement.query(By.css('[data-testid="no-teacher-warning"]'))).not.toBeNull();
    component['submitCreate']();
    http.expectNone(api('/schedule-slots'));
  });

  it('rejects a time range whose end is not after the start', async () => {
    await createComponent({ queryParams: { course_id: '00000000-0000-0000-0000-0000000000c1' } });
    initialRequest.flush(emptyPage);
    fixture.detectChanges();
    openCreate();
    http
      .expectOne((r) => r.url === api('/courses/00000000-0000-0000-0000-0000000000c1/subjects'))
      .flush(emptyList);
    fixture.detectChanges();

    const component = fixture.componentInstance;
    component['createForm'].patchValue(
      {
        course_id: '00000000-0000-0000-0000-0000000000c1',
        course_subject_id: '00000000-0000-0000-0000-0000000000c2',
        starts_at: '10:00',
        ends_at: '09:00',
      },
      { emitEvent: false },
    );
    component['submitCreate']();
    fixture.detectChanges();
    expect(component['createForm'].controls.ends_at.hasError('timeOrder')).toBe(true);
    http.expectNone((r) => r.url === api('/schedule-slots') && r.method === 'POST');
  });

  it('normalizes the times to HH:MM:SS and sends only the four fields', async () => {
    await createComponent({ queryParams: { course_id: '00000000-0000-0000-0000-0000000000c1' } });
    initialRequest.flush(emptyPage);
    fixture.detectChanges();
    openCreate();
    http
      .expectOne((r) => r.url === api('/courses/00000000-0000-0000-0000-0000000000c1/subjects'))
      .flush(emptyList);
    fixture.detectChanges();

    const component = fixture.componentInstance;
    component['assignedTeacherLabel'].set('Docente asignado: Ada Lovelace');
    component['createForm'].patchValue(
      {
        course_id: '00000000-0000-0000-0000-0000000000c1',
        course_subject_id: '00000000-0000-0000-0000-0000000000c2',
        day_of_week: '1',
        starts_at: '08:00',
        ends_at: '09:30',
      },
      { emitEvent: false },
    );
    component['submitCreate']();
    fixture.detectChanges();

    const req = http.expectOne((r) => r.url === api('/schedule-slots') && r.method === 'POST');
    expect(req.request.body).toEqual({
      course_id: '00000000-0000-0000-0000-0000000000c1',
      course_subject_id: '00000000-0000-0000-0000-0000000000c2',
      day_of_week: 1,
      starts_at: '08:00:00',
      ends_at: '09:30:00',
    });
    req.flush(slot('00000000-0000-0000-0000-000000000009'));
  });

  it('precarga las materias cuando el curso viene del filtro', async () => {
    await createComponent({ queryParams: { course_id: COURSE_A } });
    initialRequest.flush(emptyPage);
    fixture.detectChanges();
    openCreate();

    http
      .expectOne((r) => r.url === api(`/courses/${COURSE_A}/subjects`))
      .flush({ ...emptyList, items: [courseSubject('cs-a', COURSE_A, 'Matemática')], total_items: 1 });
    fixture.detectChanges();

    const labels = fixture.debugElement
      .queryAll(By.css('#slot-course-subject option'))
      .map((option) => (option.nativeElement as HTMLOptionElement).textContent?.trim());
    expect(labels).toContain('Matemática');
    expect(fixture.componentInstance['createForm'].controls.course_id.value).toBe(COURSE_A);
    const helper = fixture.debugElement
      .query(By.css('#slot-course-subject'))
      .parent?.query(By.css('[data-testid="helper"]'));
    expect(helper?.nativeElement.textContent).toContain('Selecciona la materia del bloque');
  });

  it('recarga las materias al cambiar el curso e ignora la respuesta tardía del anterior', async () => {
    await createComponent();
    initialRequest.flush(emptyPage);
    fixture.detectChanges();
    openCreate();

    const form = fixture.componentInstance['createForm'];
    form.controls.course_id.setValue(COURSE_A);
    fixture.detectChanges();
    const first = http.expectOne((r) => r.url === api(`/courses/${COURSE_A}/subjects`));

    form.controls.course_id.setValue(COURSE_B);
    fixture.detectChanges();
    const second = http.expectOne((r) => r.url === api(`/courses/${COURSE_B}/subjects`));

    // Llega primero la respuesta del curso vigente y después la del anterior.
    second.flush({
      ...emptyList,
      items: [courseSubject('cs-b', COURSE_B, 'Lengua')],
      total_items: 1,
    });
    first.flush({
      ...emptyList,
      items: [courseSubject('cs-a', COURSE_A, 'Matemática')],
      total_items: 1,
    });
    fixture.detectChanges();

    const labels = fixture.debugElement
      .queryAll(By.css('#slot-course-subject option'))
      .map((option) => (option.nativeElement as HTMLOptionElement).textContent?.trim());
    expect(labels).toContain('Lengua');
    expect(labels).not.toContain('Matemática');
    expect(form.controls.course_subject_id.value).toBe('');
  });
});
