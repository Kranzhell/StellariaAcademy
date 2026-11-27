import { ComponentFixture, TestBed } from '@angular/core/testing';
import { provideHttpClient, withInterceptors } from '@angular/common/http';
import { HttpTestingController, provideHttpClientTesting } from '@angular/common/http/testing';
import { ActivatedRoute, Router, convertToParamMap, provideRouter } from '@angular/router';
import { By } from '@angular/platform-browser';

import { baseUrlInterceptor } from '@core/http/base-url.interceptor';
import { SessionService } from '@core/session/session.service';
import { Page, SpecialistAssignmentResponse } from '@features/enrollment/enrollment.types';
import { environment } from '@env/environment';

import { TeacherAssignmentsListComponent } from './teacher-assignments-list.component';

const YEAR_ID = '00000000-0000-0000-0000-0000000000e1';

const specialist = (): SpecialistAssignmentResponse => ({
  subject: {
    id: '00000000-0000-0000-0000-0000000000e2',
    code: 'ING.PRI',
    name: 'Inglés',
    is_specialty: true,
  },
  employee: {
    id: '00000000-0000-0000-0000-0000000000e3',
    employee_code: 'DOC-003',
    employee_type: 'teacher',
    first_names: 'Emily',
    last_names: 'Torres',
  },
  course_subjects: 2,
});

function pageOf(items: SpecialistAssignmentResponse[]): Page<SpecialistAssignmentResponse> {
  return {
    items,
    page: 1,
    page_size: 50,
    total_pages: 1,
    total_items: items.length,
  };
}

const emptyPage = pageOf([]);
const yearsPage = {
  items: [
    {
      id: YEAR_ID,
      code: '2026-2027',
      name: 'Año Escolar 2026-2027',
      start_date: '2026-09-01',
      end_date: '2027-07-31',
      status: 'active',
    },
  ],
  page: 1,
  page_size: 50,
  total_pages: 1,
  total_items: 1,
};

const yearsUrl = `${environment.apiBaseUrl}/school-years?page=1&page_size=50`;
const specialistsUrl = `${environment.apiBaseUrl}/specialist-assignments?school_year_id=${YEAR_ID}&page=1&page_size=50`;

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
    TestBed.inject(SessionService).start({
      token: 'jwt-test',
      username: 'director',
      expires_at: '2030-01-01T00:00:00Z',
      user_id: '00000000-0000-0000-0000-000000000001',
      employee_id: null,
      email: 'director@example.com',
      role: 'director',
    });
    fixture = TestBed.createComponent(TeacherAssignmentsListComponent);
    http = TestBed.inject(HttpTestingController);
    fixture.detectChanges();
  }

  function flushInitialLoad(items: SpecialistAssignmentResponse[] = []): void {
    http.expectOne(yearsUrl).flush(yearsPage);
    http.expectOne(specialistsUrl).flush(pageOf(items));
    fixture.detectChanges();
  }

  beforeEach(() => {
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

  afterEach(() => http.verify());

  it('loads the school years and preselects the active one', async () => {
    await createComponent();
    http.expectOne(yearsUrl).flush(yearsPage);
    http.expectOne(specialistsUrl).flush(emptyPage);
    fixture.detectChanges();

    expect(fixture.componentInstance['selectedYear']()).toBe(YEAR_ID);
  });

  it('renders the specialist with subject, teacher and course count', async () => {
    await createComponent();
    flushInitialLoad([specialist()]);

    const text = fixture.nativeElement.textContent as string;
    expect(text).toContain('Inglés');
    expect(text).toContain('Torres, Emily');
    expect(text).toContain('DOC-003');
    expect(text).toContain('2 secciones del año');
  });

  it('shows an empty state when the year has no specialists', async () => {
    await createComponent();
    flushInitialLoad([]);
    expect(fixture.debugElement.query(By.css('[data-testid="empty"]'))).not.toBeNull();
  });

  it('sends the search term to the server after debounce', async () => {
    await createComponent();
    flushInitialLoad([specialist()]);

    fixture.componentInstance['searchControl'].setValue('Inglés');
    await new Promise((resolve) => setTimeout(resolve, 350));
    fixture.detectChanges();

    const request = http.expectOne(
      (candidate) =>
        candidate.url === `${environment.apiBaseUrl}/specialist-assignments` &&
        candidate.params.get('q') === 'Inglés',
    );
    expect(request.request.params.get('school_year_id')).toBe(YEAR_ID);
    request.flush(pageOf([specialist()]));
    fixture.detectChanges();
    expect(fixture.nativeElement.textContent).toContain('Inglés');
  });

  it('preselecciona el empleado del deep-link solo en la primera apertura', async () => {
    const employeeId = '00000000-0000-0000-0000-0000000000e3';
    await TestBed.configureTestingModule({
      imports: [TeacherAssignmentsListComponent],
      providers: [
        provideHttpClient(withInterceptors([baseUrlInterceptor])),
        provideHttpClientTesting(),
        provideRouter([]),
        {
          provide: ActivatedRoute,
          useValue: { snapshot: { queryParamMap: convertToParamMap({ employee_id: employeeId }) } },
        },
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
    vi.spyOn(TestBed.inject(Router), 'navigate').mockResolvedValue(true);
    fixture = TestBed.createComponent(TeacherAssignmentsListComponent);
    http = TestBed.inject(HttpTestingController);
    fixture.detectChanges();
    flushInitialLoad([]);

    const open = () => {
      fixture.debugElement
        .query(By.css('[data-testid="open-create-specialist"]'))
        .nativeElement.click();
      fixture.detectChanges();
      http
        .expectOne(`${environment.apiBaseUrl}/subjects?is_specialty=true&page=1`)
        .flush({ ...emptyPage, items: [] });
      http
        .expectOne(
          `${environment.apiBaseUrl}/specialist-assignments/available-teachers?school_year_id=${YEAR_ID}&for=specialist`,
        )
        .flush([]);
      http.expectOne(specialistsUrl).flush(emptyPage);
      fixture.detectChanges();
    };

    open();
    expect(fixture.componentInstance['createForm'].controls.employee_id.value).toBe(employeeId);
    fixture.componentInstance['closeCreateDialog']();
    fixture.detectChanges();
    open();
    expect(fixture.componentInstance['createForm'].controls.employee_id.value).toBe('');
  });

  it('muestra la acción de asignar en la cabecera, como en Cursos', async () => {
    await createComponent();
    flushInitialLoad([]);
    expect(
      fixture.debugElement.query(By.css('header [data-testid="open-create-specialist"]')),
    ).not.toBeNull();
  });

  it('creates a specialist assignment for the selected year', async () => {
    await createComponent();
    flushInitialLoad([]);

    fixture.debugElement
      .query(By.css('[data-testid="open-create-specialist"]'))
      .nativeElement.click();
    fixture.detectChanges();

    http
      .expectOne(`${environment.apiBaseUrl}/subjects?is_specialty=true&page=1`)
      .flush({
        items: [specialist().subject],
        page: 1,
        page_size: 25,
        total_pages: 1,
        total_items: 1,
      });
    http
      .expectOne(
        `${environment.apiBaseUrl}/specialist-assignments/available-teachers?school_year_id=${YEAR_ID}&for=specialist`,
      )
      .flush([specialist().employee]);
    // El modal consulta las asignaciones del año elegido, no las de la lista.
    http.expectOne(specialistsUrl).flush(emptyPage);
    fixture.detectChanges();

    const component = fixture.componentInstance;
    expect(component['subjectOptions']()[0].label).toBe('ING.PRI · Inglés');
    component['createForm'].patchValue({
      subject_id: specialist().subject.id,
      employee_id: specialist().employee.id,
    });

    const form = fixture.debugElement.query(By.css('form#create-specialist-form'))
      .nativeElement as HTMLFormElement;
    form.requestSubmit();
    fixture.detectChanges();

    const req = http.expectOne(`${environment.apiBaseUrl}/specialist-assignments`);
    expect(req.request.method).toBe('POST');
    expect(req.request.body).toEqual({
      school_year_id: YEAR_ID,
      subject_id: specialist().subject.id,
      employee_id: specialist().employee.id,
    });
    req.flush(specialist());

    http.expectOne(specialistsUrl).flush(pageOf([specialist()]));
    fixture.detectChanges();
    expect(fixture.nativeElement.textContent).toContain('Inglés');
  });

  it('removes a specialist assignment with the year, subject and employee', async () => {
    await createComponent();
    flushInitialLoad([specialist()]);

    fixture.debugElement
      .query(By.css('[data-testid="remove-specialist"]'))
      .nativeElement.click();
    fixture.detectChanges();

    const confirm = fixture.debugElement
      .queryAll(By.css('stl-confirm-dialog button'))
      .find((button) => button.nativeElement.textContent.includes('Quitar'));
    expect(confirm).toBeDefined();
    (confirm!.nativeElement as HTMLButtonElement).click();
    fixture.detectChanges();

    const req = http.expectOne(
      `${environment.apiBaseUrl}/specialist-assignments?school_year_id=${YEAR_ID}&subject_id=${specialist().subject.id}&employee_id=${specialist().employee.id}`,
    );
    expect(req.request.method).toBe('DELETE');
    req.flush(null, { status: 204, statusText: 'No Content' });

    http.expectOne(specialistsUrl).flush(emptyPage);
    fixture.detectChanges();
    expect(fixture.debugElement.query(By.css('[data-testid="empty"]'))).not.toBeNull();
  });
});
