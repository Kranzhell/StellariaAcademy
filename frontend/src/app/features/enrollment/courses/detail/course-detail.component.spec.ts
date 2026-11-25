import { ComponentFixture, TestBed } from '@angular/core/testing';
import { provideHttpClient, withInterceptors } from '@angular/common/http';
import { HttpTestingController, provideHttpClientTesting } from '@angular/common/http/testing';
import { provideRouter, Router } from '@angular/router';
import { By } from '@angular/platform-browser';

import { baseUrlInterceptor } from '@core/http/base-url.interceptor';
import { Role } from '@core/auth/permissions';
import { SessionService } from '@core/session/session.service';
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
  assistant_teacher_id: null,
  assistant_teacher: null,
  substitute_teacher_id: null,
  substitute_teacher: null,
  max_capacity: 30,
  grading_regime: 'qualitative_primary',
  school_year: { id: '00000000-0000-0000-0000-0000000000b1', code: '2026', name: 'Año 2026' },
  academic_level: {
    id: '00000000-0000-0000-0000-0000000000b2',
    level_number: 1,
    name: '1er nivel',
    stage: 'primary',
    grading_regime: 'qualitative_primary',
  },
};

const emptyCourseSubjects: Page<unknown> = {
  items: [],
  page: 1,
  page_size: 25,
  total_pages: 1,
  total_items: 0,
};

const courseSubjectsUrl = `${environment.apiBaseUrl}/courses/${COURSE_ID}/subjects?page=1`;
const enrollmentCountUrl = `${environment.apiBaseUrl}/enrollments?course_id=${COURSE_ID}&status=active&page=1&page_size=1`;

const activeEnrollments = {
  items: [],
  page: 1,
  page_size: 1,
  total_pages: 1,
  total_items: 0,
};

const courseSubjectsPage = (items: unknown[]) => ({
  items,
  page: 1,
  page_size: 25,
  total_pages: 1,
  total_items: items.length,
});

const assignmentsPage = (items: unknown[]) => ({
  items,
  page: 1,
  page_size: 20,
  total_pages: 1,
  total_items: items.length,
});

const regularSubject = {
  id: 'cs-regular',
  course_id: COURSE_ID,
  subject_id: 'subject-regular',
  weekly_hours: 4,
  report_card_order: null,
  grading_regime: 'qualitative_primary',
  subject: { id: 'subject-regular', code: 'MAT', name: 'Matemática', is_specialty: false },
};

const specialtySubject = {
  id: 'cs-specialty',
  course_id: COURSE_ID,
  subject_id: 'subject-specialty',
  weekly_hours: 2,
  report_card_order: null,
  grading_regime: 'qualitative_primary',
  subject: { id: 'subject-specialty', code: 'MUS', name: 'Música', is_specialty: true },
};

const assignmentsUrl = (courseSubjectId: string) =>
  `${environment.apiBaseUrl}/teacher-assignments?course_subject_id=${courseSubjectId}&page=1&page_size=20`;

const availableTeachersUrl = (role: string) =>
  `${environment.apiBaseUrl}/specialist-assignments/available-teachers?school_year_id=${course.school_year_id}&for=${role}&exclude_course_id=${COURSE_ID}`;

const homeroomCourse: CourseResponse = {
  ...course,
  homeroom_teacher_id: '00000000-0000-0000-0000-0000000000c1',
  homeroom_teacher: {
    id: '00000000-0000-0000-0000-0000000000c1',
    employee_code: 'DOC-1',
    employee_type: 'teacher',
    first_names: 'Ada',
    last_names: 'Lovelace',
  },
  assistant_teacher_id: '00000000-0000-0000-0000-0000000000c2',
  assistant_teacher: {
    id: '00000000-0000-0000-0000-0000000000c2',
    employee_code: 'DOC-2',
    employee_type: 'teacher',
    first_names: 'Grace',
    last_names: 'Hopper',
  },
};

describe('CourseDetailComponent', () => {
  let fixture: ComponentFixture<CourseDetailComponent>;
  let http: HttpTestingController;

  async function createComponent(role?: Role): Promise<void> {
    sessionStorage.clear();
    await TestBed.configureTestingModule({
      imports: [CourseDetailComponent],
      providers: [
        provideHttpClient(withInterceptors([baseUrlInterceptor])),
        provideHttpClientTesting(),
        provideRouter([]),
      ],
    }).compileComponents();
    if (role) {
      TestBed.inject(SessionService).start({
        token: 'jwt-fake',
        username: 'director',
        expires_at: '2030-01-01T00:00:00Z',
        user_id: '00000000-0000-0000-0000-0000000000b0',
        employee_id: null,
        email: 'director@example.com',
        role,
      });
    }
    fixture = TestBed.createComponent(CourseDetailComponent);
    fixture.componentRef.setInput('id', COURSE_ID);
    http = TestBed.inject(HttpTestingController);
    fixture.detectChanges();
  }

  afterEach(() => http.verify());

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

  it('fetches the course and its course_subjects on load', async () => {
    await createComponent();
    const courseReq = http.expectOne(`${environment.apiBaseUrl}/courses/${COURSE_ID}`);
    expect(courseReq.request.method).toBe('GET');
    courseReq.flush(course);
    const csReq = http.expectOne(courseSubjectsUrl);
    csReq.flush(emptyCourseSubjects);
    http.expectOne(enrollmentCountUrl).flush(activeEnrollments);
  });

  it('renders the course section and year-school label', async () => {
    await createComponent();
    http.expectOne(`${environment.apiBaseUrl}/courses/${COURSE_ID}`).flush(course);
    http.expectOne(courseSubjectsUrl).flush(emptyCourseSubjects);
    http.expectOne(enrollmentCountUrl).flush(activeEnrollments);
    fixture.detectChanges();
    expect(fixture.nativeElement.textContent).toContain('Sección A');
    expect(fixture.nativeElement.textContent).toContain('Año 2026');
  });

  it('renders the unique section as «Única»', async () => {
    await createComponent();
    http
      .expectOne(`${environment.apiBaseUrl}/courses/${COURSE_ID}`)
      .flush({ ...course, section: 'U' });
    http.expectOne(courseSubjectsUrl).flush(emptyCourseSubjects);
    http.expectOne(enrollmentCountUrl).flush(activeEnrollments);
    fixture.detectChanges();
    expect(fixture.nativeElement.textContent).toContain('Sección Única');
  });

  it('opens the create dialog prefilled to add a new section of the same grade', async () => {
    await createComponent(Role.Director);
    http.expectOne(`${environment.apiBaseUrl}/courses/${COURSE_ID}`).flush(course);
    http.expectOne(courseSubjectsUrl).flush(emptyCourseSubjects);
    http.expectOne(enrollmentCountUrl).flush(activeEnrollments);
    fixture.detectChanges();

    const navigate = vi.spyOn(TestBed.inject(Router), 'navigate').mockResolvedValue(true);
    fixture.debugElement.query(By.css('[data-testid="open-new-section"]')).nativeElement.click();

    expect(navigate).toHaveBeenCalledWith(['/enrollment/courses'], {
      queryParams: {
        new: 1,
        school_year_id: course.school_year_id,
        academic_level_id: course.academic_level_id,
      },
    });
  });

  it('renders the homeroom teacher name instead of the raw UUID', async () => {
    await createComponent();
    http.expectOne(`${environment.apiBaseUrl}/courses/${COURSE_ID}`).flush(homeroomCourse);
    http.expectOne(courseSubjectsUrl).flush(emptyCourseSubjects);
    http.expectOne(enrollmentCountUrl).flush(activeEnrollments);
    fixture.detectChanges();
    expect(fixture.nativeElement.textContent).toContain('Lovelace, Ada (DOC-1)');
    expect(fixture.nativeElement.textContent).not.toContain(
      '00000000-0000-0000-0000-0000000000c1',
    );
  });

  it('shows the specialty badge and the assigned teacher per subject', async () => {
    await createComponent();
    http.expectOne(`${environment.apiBaseUrl}/courses/${COURSE_ID}`).flush(course);
    http.expectOne(courseSubjectsUrl).flush({
      items: [
        {
          id: 'cs-1',
          course_id: COURSE_ID,
          subject_id: 'subject-1',
          weekly_hours: 4,
          report_card_order: null,
          grading_regime: 'qualitative_primary',
          subject: { id: 'subject-1', code: 'MAT', name: 'Matemática', is_specialty: true },
        },
      ],
      page: 1,
      page_size: 25,
      total_pages: 1,
      total_items: 1,
    });
    http.expectOne(enrollmentCountUrl).flush(activeEnrollments);
    http
      .expectOne(
        `${environment.apiBaseUrl}/teacher-assignments?course_subject_id=cs-1&page=1&page_size=20`,
      )
      .flush({
        items: [
          {
            id: 'ta-1',
            course_subject_id: 'cs-1',
            employee_id: 'employee-1',
            role: 'primary',
            status: 'active',
            valid_from: '2026-01-01',
            valid_until: null,
            workload_percentage: '100.00',
            course_subject: null,
            employee: {
              id: 'employee-1',
              employee_code: 'DOC-1',
              employee_type: 'teacher',
              first_names: 'Ada',
              last_names: 'Lovelace',
            },
          },
        ],
        page: 1,
        page_size: 20,
        total_pages: 1,
        total_items: 1,
      });
    fixture.detectChanges();
    const text = fixture.nativeElement.textContent as string;
    expect(text).toContain('Especialidad');
    expect(text).toContain('Principal:');
    expect(text).toContain('Lovelace, Ada');

    // La lista es solo lectura: no hay excepciones de pensum por curso.
    for (const testId of [
      'open-add-subject',
      'open-edit-cs',
      'open-remove-cs',
      'open-assign',
      'assign-specialist',
      'config-add-subject',
    ]) {
      expect(fixture.debugElement.query(By.css(`[data-testid="${testId}"]`))).toBeNull();
    }
    const links = fixture.debugElement.queryAll(By.css('a[href="/enrollment/teacher-assignments"]'));
    expect(links.length).toBeGreaterThan(0);
  });

  it('shows the classroom team in the course card', async () => {
    await createComponent();
    http.expectOne(`${environment.apiBaseUrl}/courses/${COURSE_ID}`).flush(homeroomCourse);
    http.expectOne(courseSubjectsUrl).flush(emptyCourseSubjects);
    http.expectOne(enrollmentCountUrl).flush(activeEnrollments);
    fixture.detectChanges();

    const text = fixture.nativeElement.textContent as string;
    expect(text).toContain('Docente auxiliar');
    expect(text).toContain('Hopper, Grace');
    expect(text).toContain('Docente suplente');
  });

  it('edits the classroom team with tri-state ids', async () => {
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
    await createComponent(Role.Director);
    http.expectOne(`${environment.apiBaseUrl}/courses/${COURSE_ID}`).flush(homeroomCourse);
    http.expectOne(courseSubjectsUrl).flush(emptyCourseSubjects);
    http.expectOne(enrollmentCountUrl).flush(activeEnrollments);
    fixture.detectChanges();

    fixture.debugElement
      .query(By.css('[data-testid="open-edit-course"]'))
      .nativeElement.click();
    fixture.detectChanges();

    const free = {
      id: '00000000-0000-0000-0000-0000000000c9',
      employee_code: 'DOC-9',
      employee_type: 'teacher',
      first_names: 'Pedro',
      last_names: 'Rivas',
    };
    for (const role of ['homeroom', 'assistant', 'substitute']) {
      http
        .expectOne(
          `${environment.apiBaseUrl}/specialist-assignments/available-teachers?school_year_id=${course.school_year_id}&for=${role}&exclude_course_id=${COURSE_ID}`,
        )
        .flush([free]);
    }
    fixture.detectChanges();

    const component = fixture.componentInstance;
    const form = component['editForm'];
    expect(form.controls.assistant_teacher_id.value).toBe(
      '00000000-0000-0000-0000-0000000000c2',
    );
    form.patchValue({
      assistant_teacher_id: '',
      substitute_teacher_id: free.id,
    });

    const htmlForm = fixture.debugElement.query(By.css('form#edit-course-form'))
      .nativeElement as HTMLFormElement;
    htmlForm.requestSubmit();
    fixture.detectChanges();

    const req = http.expectOne(`${environment.apiBaseUrl}/courses/${COURSE_ID}`);
    expect(req.request.method).toBe('PATCH');
    expect(req.request.body).toEqual({
      max_capacity: homeroomCourse.max_capacity,
      homeroom_teacher_id: homeroomCourse.homeroom_teacher_id,
      assistant_teacher_id: null,
      substitute_teacher_id: free.id,
    });
    req.flush({
      ...homeroomCourse,
      assistant_teacher_id: null,
      assistant_teacher: null,
      substitute_teacher_id: free.id,
      substitute_teacher: free,
    });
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

  it('shows the configuration checklist and links enrollment with the course preselected', async () => {
    await createComponent(Role.Director);
    http.expectOne(`${environment.apiBaseUrl}/courses/${COURSE_ID}`).flush(course);
    http.expectOne(courseSubjectsUrl).flush(emptyCourseSubjects);
    http.expectOne(enrollmentCountUrl).flush(activeEnrollments);
    fixture.detectChanges();

    const block = fixture.debugElement.query(By.css('[data-testid="course-config-status"]'));
    expect(block).not.toBeNull();
    expect(block.nativeElement.textContent).toContain('Docente guía pendiente');
    expect(block.nativeElement.textContent).toContain('Sin materias configuradas');
    expect(block.nativeElement.textContent).toContain('0 / 30 estudiantes matriculados');

    const enrollLink = fixture.debugElement.query(By.css('[data-testid="config-enroll"]'));
    expect(enrollLink.nativeElement.getAttribute('href')).toContain(
      `/enrollment/enrollments?course_id=${COURSE_ID}`,
    );
  });

  it('offers the homeroom action, not the specialist link, for a pending regular subject', async () => {
    await createComponent(Role.Director);
    http.expectOne(`${environment.apiBaseUrl}/courses/${COURSE_ID}`).flush(course);
    http.expectOne(courseSubjectsUrl).flush(courseSubjectsPage([regularSubject]));
    http.expectOne(enrollmentCountUrl).flush(activeEnrollments);
    http.expectOne(assignmentsUrl(regularSubject.id)).flush(assignmentsPage([]));
    fixture.detectChanges();

    const text = fixture.nativeElement.textContent as string;
    expect(text).toContain('Sin docente guía asignado.');
    expect(text).not.toContain('Asignar en especialistas del año');

    const button = fixture.debugElement.query(
      By.css('[data-testid="assign-homeroom-from-subject"]'),
    );
    expect(button).not.toBeNull();
    expect(button.nativeElement.textContent).toContain('Asignar docente guía');

    button.nativeElement.click();
    fixture.detectChanges();
    for (const role of ['homeroom', 'assistant', 'substitute']) {
      http.expectOne(availableTeachersUrl(role)).flush([]);
    }
    fixture.detectChanges();

    const dialog = fixture.debugElement.query(By.css('stl-form-dialog'));
    expect(dialog.nativeElement.getAttribute('title')).toBeNull();
    expect(dialog.query(By.css('h2')).nativeElement.textContent).toContain('Asignar docente guía');
  });

  it('shows the homeroom teacher on a regular subject with no explicit assignment', async () => {
    await createComponent();
    http.expectOne(`${environment.apiBaseUrl}/courses/${COURSE_ID}`).flush(homeroomCourse);
    http.expectOne(courseSubjectsUrl).flush(courseSubjectsPage([regularSubject]));
    http.expectOne(enrollmentCountUrl).flush(activeEnrollments);
    http.expectOne(assignmentsUrl(regularSubject.id)).flush(assignmentsPage([]));
    fixture.detectChanges();

    const text = fixture.nativeElement.textContent as string;
    expect(text).toContain('Docente guía:');
    expect(text).toContain('Lovelace, Ada (DOC-1)');
    expect(text).not.toContain('Sin docente asignado.');
    expect(text).not.toContain('Sin docente guía asignado.');
    expect(
      fixture.debugElement.query(By.css('[data-testid="assign-homeroom-from-subject"]')),
    ).toBeNull();
  });

  it('keeps the specialist link for a specialty subject with no teacher', async () => {
    await createComponent(Role.Director);
    http.expectOne(`${environment.apiBaseUrl}/courses/${COURSE_ID}`).flush(course);
    http.expectOne(courseSubjectsUrl).flush(courseSubjectsPage([specialtySubject]));
    http.expectOne(enrollmentCountUrl).flush(activeEnrollments);
    http.expectOne(assignmentsUrl(specialtySubject.id)).flush(assignmentsPage([]));
    fixture.detectChanges();

    const text = fixture.nativeElement.textContent as string;
    expect(text).toContain('Sin docente asignado.');
    expect(text).not.toContain('Sin docente guía asignado.');
    expect(
      fixture.debugElement.query(By.css('[data-testid="assign-homeroom-from-subject"]')),
    ).toBeNull();
    const link = fixture.debugElement.query(
      By.css('[data-testid="assign-specialist-from-subject"]'),
    );
    expect(link).not.toBeNull();
    expect(link.nativeElement.textContent).toContain('Asignar en especialistas del año');
  });

  it('blocks saving the course when one teacher fills two classroom roles', async () => {
    await createComponent(Role.Director);
    http.expectOne(`${environment.apiBaseUrl}/courses/${COURSE_ID}`).flush(homeroomCourse);
    http.expectOne(courseSubjectsUrl).flush(emptyCourseSubjects);
    http.expectOne(enrollmentCountUrl).flush(activeEnrollments);
    fixture.detectChanges();

    fixture.debugElement
      .query(By.css('[data-testid="open-edit-course"]'))
      .nativeElement.click();
    fixture.detectChanges();

    const repeated = {
      id: '00000000-0000-0000-0000-0000000000c9',
      employee_code: 'DOC-9',
      employee_type: 'teacher',
      first_names: 'Pedro',
      last_names: 'Rivas',
    };
    for (const role of ['homeroom', 'assistant', 'substitute']) {
      http.expectOne(availableTeachersUrl(role)).flush([repeated]);
    }
    fixture.detectChanges();

    const form = fixture.componentInstance['editForm'];
    form.patchValue({
      homeroom_teacher_id: repeated.id,
      assistant_teacher_id: repeated.id,
    });
    fixture.detectChanges();

    expect(form.hasError('duplicateTeacher')).toBe(true);
    expect(
      fixture.debugElement.query(By.css('[data-testid="duplicate-team-error"]')),
    ).not.toBeNull();

    const htmlForm = fixture.debugElement.query(By.css('form#edit-course-form'))
      .nativeElement as HTMLFormElement;
    htmlForm.requestSubmit();
    fixture.detectChanges();

    expect(form.touched).toBe(true);
    http.expectNone(`${environment.apiBaseUrl}/courses/${COURSE_ID}`);
  });
});