import { ComponentFixture, TestBed } from '@angular/core/testing';
import { provideHttpClient, withInterceptors } from '@angular/common/http';
import { HttpTestingController, provideHttpClientTesting } from '@angular/common/http/testing';
import { provideRouter, Router } from '@angular/router';
import { By } from '@angular/platform-browser';

import { Role } from '@core/auth/permissions';
import { baseUrlInterceptor } from '@core/http/base-url.interceptor';
import { SessionService } from '@core/session/session.service';
import { CourseResponse, Page } from '@features/enrollment/enrollment.types';
import { environment } from '@env/environment';

import { CoursesListComponent } from './courses-list.component';

const course = (id: string, homeroomTeacherId: string | null): CourseResponse => ({
  id,
  school_year_id: '00000000-0000-0000-0000-0000000000a1',
  academic_level_id: '00000000-0000-0000-0000-0000000000a2',
  section: 'A',
  homeroom_teacher_id: homeroomTeacherId,
  max_capacity: 30,
  grading_regime: 'qualitative_primary',
  school_year: { id: '00000000-0000-0000-0000-0000000000a1', code: '2026', name: 'Año 2026' },
  academic_level: {
    id: '00000000-0000-0000-0000-0000000000a2',
    level_number: 1,
    name: '1er nivel',
    stage: 'primary',
    grading_regime: 'qualitative_primary',
  },
  homeroom_teacher: null,
  assistant_teacher_id: null,
  assistant_teacher: null,
  substitute_teacher_id: null,
  substitute_teacher: null,
});

function pageOf(
  items: CourseResponse[],
  page = 1,
  totalPages = 1,
): Page<CourseResponse> {
  return {
    items,
    page,
    page_size: 25,
    total_pages: totalPages,
    total_items: items.length,
  };
}

const emptyPage = pageOf([]);
const TEACHER_ID = '00000000-0000-0000-0000-0000000000b1';

describe('CoursesListComponent', () => {
  let fixture: ComponentFixture<CoursesListComponent>;
  let http: HttpTestingController;

  async function createComponent(role?: Role): Promise<void> {
    sessionStorage.clear();
    await TestBed.configureTestingModule({
      imports: [CoursesListComponent],
      providers: [
        provideHttpClient(withInterceptors([baseUrlInterceptor])),
        provideHttpClientTesting(),
        provideRouter([]),
      ],
    }).compileComponents();
    if (role) {
      TestBed.inject(SessionService).start({
        token: 'jwt-fake',
        username: 'teacher',
        expires_at: '2030-01-01T00:00:00Z',
        user_id: '00000000-0000-0000-0000-0000000000b0',
        employee_id: TEACHER_ID,
        email: `${role}@example.com`,
        role,
      });
    }
    fixture = TestBed.createComponent(CoursesListComponent);
    http = TestBed.inject(HttpTestingController);
    // El listado preselecciona el año vigente; se responde aquí para que todas
    // las peticiones de cursos lleguen ya filtradas por `school_year_id`.
    http.expectOne(`${environment.apiBaseUrl}/school-years?page=1`).flush({
      items: [
        {
          id: 'year-active',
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
    });
  }

  afterEach(() => http.verify());

  it('fetches the first page on init with page/page_size', async () => {
    await createComponent();
    fixture.detectChanges();
    const req = http.expectOne(`${environment.apiBaseUrl}/courses?page=1&page_size=25&school_year_id=year-active`);
    expect(req.request.method).toBe('GET');
    expect(req.request.params.get('page')).toBe('1');
    expect(req.request.params.get('page_size')).toBe('25');
    req.flush(emptyPage);
  });

  it('shows an empty state when no courses are returned', async () => {
    await createComponent();
    fixture.detectChanges();
    http.expectOne(`${environment.apiBaseUrl}/courses?page=1&page_size=25&school_year_id=year-active`).flush(emptyPage);
    fixture.detectChanges();
    expect(fixture.debugElement.query(By.css('[data-testid="empty"]'))).not.toBeNull();
  });

  it('renders one card per course with link to the detail', async () => {
    await createComponent();
    fixture.detectChanges();
    http.expectOne(`${environment.apiBaseUrl}/courses?page=1&page_size=25&school_year_id=year-active`).flush(
      pageOf([course('00000000-0000-0000-0000-000000000001', null)]),
    );
    fixture.detectChanges();
    const cards = fixture.debugElement.queryAll(By.css('a[href*="/enrollment/courses/"]'));
    expect(cards.length).toBe(1);
  });

  it('shows the homeroom-filter banner when the role is Teacher', async () => {
    await createComponent(Role.Teacher);
    fixture.detectChanges();
    http.expectOne(`${environment.apiBaseUrl}/courses?page=1&page_size=25&school_year_id=year-active`).flush(emptyPage);
    fixture.detectChanges();
    expect(
      fixture.debugElement.query(By.css('[data-testid="homeroom-filter-banner"]')),
    ).not.toBeNull();
  });

  it('hides the homeroom-filter banner when the role is Director', async () => {
    await createComponent(Role.Director);
    fixture.detectChanges();
    http.expectOne(`${environment.apiBaseUrl}/courses?page=1&page_size=25&school_year_id=year-active`).flush(emptyPage);
    fixture.detectChanges();
    expect(
      fixture.debugElement.query(By.css('[data-testid="homeroom-filter-banner"]')),
    ).toBeNull();
  });

  it('hides the create button for Administrative (no CourseManage)', async () => {
    await createComponent(Role.Administrative);
    fixture.detectChanges();
    http.expectOne(`${environment.apiBaseUrl}/courses?page=1&page_size=25&school_year_id=year-active`).flush(emptyPage);
    fixture.detectChanges();
    expect(fixture.debugElement.query(By.css('[data-testid="open-create"]'))).toBeNull();
  });

  it('shows the create button for Director (CourseManage)', async () => {
    await createComponent(Role.Director);
    fixture.detectChanges();
    http.expectOne(`${environment.apiBaseUrl}/courses?page=1&page_size=25&school_year_id=year-active`).flush(emptyPage);
    fixture.detectChanges();
    expect(fixture.debugElement.query(By.css('[data-testid="open-create"]'))).not.toBeNull();
  });

  it('shows a retryable error state when the GET fails instead of an empty list', async () => {
    await createComponent();
    fixture.detectChanges();
    http.expectOne(`${environment.apiBaseUrl}/courses?page=1&page_size=25&school_year_id=year-active`).flush(
      { error: 'internal_error', description: 'Fallo del servidor' },
      { status: 500, statusText: 'Server Error' },
    );
    fixture.detectChanges();

    const error = fixture.debugElement.query(By.css('[data-testid="load-error"]'));
    expect(error).not.toBeNull();
    expect(error.nativeElement.textContent).toContain('Fallo del servidor');
    expect(fixture.debugElement.query(By.css('[data-testid="empty"]'))).toBeNull();

    error.query(By.css('button')).nativeElement.click();
    http.expectOne(`${environment.apiBaseUrl}/courses?page=1&page_size=25&school_year_id=year-active`).flush(emptyPage);
    fixture.detectChanges();

    expect(fixture.debugElement.query(By.css('[data-testid="load-error"]'))).toBeNull();
  });

  it('sends the search term to the server after debounce', async () => {
    await createComponent();
    fixture.detectChanges();
    http.expectOne(`${environment.apiBaseUrl}/courses?page=1&page_size=25&school_year_id=year-active`).flush(emptyPage);
    fixture.detectChanges();

    fixture.componentInstance['searchControl'].setValue('4.to');
    await new Promise((resolve) => setTimeout(resolve, 350));
    fixture.detectChanges();

    const request = http.expectOne(
      (candidate) =>
        candidate.url === `${environment.apiBaseUrl}/courses` &&
        candidate.params.get('q') === '4.to',
    );
    expect(request.request.params.get('page')).toBe('1');
    request.flush(pageOf([course('00000000-0000-0000-0000-000000000002', null)]));
    fixture.detectChanges();
    expect(
      fixture.debugElement.queryAll(By.css('a[href*="/enrollment/courses/"]')).length,
    ).toBe(1);
  });

  it('preselecciona el año vigente y recarga al cambiar de año escolar', async () => {
    await createComponent();
    fixture.detectChanges();
    http.expectOne(`${environment.apiBaseUrl}/courses?page=1&page_size=25&school_year_id=year-active`).flush(emptyPage);
    fixture.detectChanges();

    expect(fixture.componentInstance['yearControl'].value).toBe('year-active');
    expect(fixture.debugElement.query(By.css('[data-testid="courses-year"]'))).not.toBeNull();
    expect(fixture.nativeElement.textContent).not.toContain('año escolar o nivel');

    fixture.componentInstance['yearControl'].setValue('year-planned');
    const req = http.expectOne(
      `${environment.apiBaseUrl}/courses?page=1&page_size=25&school_year_id=year-planned`,
    );
    expect(req.request.params.get('school_year_id')).toBe('year-planned');
    req.flush(emptyPage);
  });

  describe('create course dialog', () => {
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

    it('filters closed years and inactive levels, preselects the active year and navigates after creating', async () => {
      await createComponent(Role.Director);
      http.expectOne(`${environment.apiBaseUrl}/courses?page=1&page_size=25&school_year_id=year-active`).flush(emptyPage);
      fixture.detectChanges();

      fixture.debugElement.query(By.css('[data-testid="open-create"]')).nativeElement.click();
      fixture.detectChanges();

      http
        .expectOne(`${environment.apiBaseUrl}/school-years?page=1`)
        .flush({
          items: [
            { id: 'year-closed', code: '2024-2025', name: 'Año Escolar 2024-2025', start_date: '2024-09-01', end_date: '2025-07-31', status: 'closed' },
            { id: 'year-planned', code: '2027-2028', name: 'Año Escolar 2027-2028', start_date: '2027-09-01', end_date: '2028-07-31', status: 'planned' },
            { id: 'year-active', code: '2026-2027', name: 'Año Escolar 2026-2027', start_date: '2026-09-01', end_date: '2027-07-31', status: 'active' },
          ],
          page: 1,
          page_size: 50,
          total_pages: 1,
          total_items: 3,
        });
      http.expectOne(`${environment.apiBaseUrl}/academic-levels`).flush([
        { id: 'level-active', level_number: 4, name: '4.to Grado', stage: 'primary', grading_regime: 'qualitative_primary', stage_order: 2, is_active: true },
        { id: 'level-inactive', level_number: 5, name: '5.to Grado', stage: 'primary', grading_regime: 'qualitative_primary', stage_order: 2, is_active: false },
        { id: 'level-inactive-two', level_number: 6, name: '6.to Grado', stage: 'primary', grading_regime: 'qualitative_primary', stage_order: 2, is_active: false },
      ]);
      const available = [
        {
          id: TEACHER_ID,
          employee_code: 'DOC-001',
          employee_type: 'teacher',
          first_names: 'Ada',
          last_names: 'Lovelace',
        },
      ];
      for (const role of ['homeroom', 'assistant', 'substitute']) {
        http
          .expectOne(
            `${environment.apiBaseUrl}/specialist-assignments/available-teachers?school_year_id=year-active&for=${role}`,
          )
          .flush(available);
      }
      fixture.detectChanges();

      const component = fixture.componentInstance;
      expect(component['createForm'].controls.school_year_id.value).toBe('year-active');
      expect(component['schoolYearOptions']().map((option) => option.value)).toEqual([
        'year-planned',
        'year-active',
      ]);
      expect(component['academicLevelOptions']().map((option) => option.value)).toEqual([
        'level-active',
      ]);
      expect(fixture.debugElement.query(By.css('#course-homeroom-teacher'))).not.toBeNull();

      const navigate = vi.spyOn(TestBed.inject(Router), 'navigate').mockResolvedValue(true);
      component['createForm'].patchValue({
        academic_level_id: 'level-active',
        max_capacity: 30,
        homeroom_teacher_id: TEACHER_ID,
      });

      // Vista previa: no hay secciones hermanas todavía → «U» (Única).
      http
        .expectOne(
          `${environment.apiBaseUrl}/courses?school_year_id=year-active&academic_level_id=level-active&page=1`,
        )
        .flush(emptyPage);
      fixture.detectChanges();
      expect(fixture.debugElement.query(By.css('[data-testid="section-preview"]'))?.nativeElement.textContent).toContain(
        '«U» (Única)',
      );

      const form = fixture.debugElement.query(By.css('form#create-course-form'))
        .nativeElement as HTMLFormElement;
      form.requestSubmit();
      fixture.detectChanges();

      const req = http.expectOne(`${environment.apiBaseUrl}/courses`);
      expect(req.request.method).toBe('POST');
      expect(req.request.body).toEqual({
        school_year_id: 'year-active',
        academic_level_id: 'level-active',
        max_capacity: 30,
        homeroom_teacher_id: TEACHER_ID,
        assistant_teacher_id: null,
        substitute_teacher_id: null,
      });
      req.flush({ ...course('00000000-0000-0000-0000-000000000001', TEACHER_ID), section: 'A' });
      fixture.detectChanges();

      expect(navigate).toHaveBeenCalledWith([
        '/enrollment/courses',
        '00000000-0000-0000-0000-000000000001',
      ]);
    });

    it('previews the promotion of an existing unique section', async () => {
      await createComponent(Role.Director);
      http.expectOne(`${environment.apiBaseUrl}/courses?page=1&page_size=25&school_year_id=year-active`).flush(emptyPage);
      fixture.detectChanges();

      fixture.debugElement.query(By.css('[data-testid="open-create"]')).nativeElement.click();
      fixture.detectChanges();

      http
        .expectOne(`${environment.apiBaseUrl}/school-years?page=1`)
        .flush({
          items: [
            { id: 'year-active', code: '2026-2027', name: 'Año Escolar 2026-2027', start_date: '2026-09-01', end_date: '2027-07-31', status: 'active' },
          ],
          page: 1,
          page_size: 50,
          total_pages: 1,
          total_items: 1,
        });
      http.expectOne(`${environment.apiBaseUrl}/academic-levels`).flush([
        { id: 'level-active', level_number: 4, name: '4.to Grado', stage: 'primary', grading_regime: 'qualitative_primary', stage_order: 2, is_active: true },
      ]);
      for (const role of ['homeroom', 'assistant', 'substitute']) {
        http
          .expectOne(
            `${environment.apiBaseUrl}/specialist-assignments/available-teachers?school_year_id=year-active&for=${role}`,
          )
          .flush([]);
      }
      fixture.detectChanges();

      const component = fixture.componentInstance;
      component['createForm'].patchValue({ academic_level_id: 'level-active' });
      http
        .expectOne(
          `${environment.apiBaseUrl}/courses?school_year_id=year-active&academic_level_id=level-active&page=1`,
        )
        .flush(pageOf([{ ...course('00000000-0000-0000-0000-000000000009', null), section: 'U' }]));
      fixture.detectChanges();

      const preview = fixture.debugElement.query(By.css('[data-testid="section-preview"]'));
      expect(preview.nativeElement.textContent).toContain('«U» pasará automáticamente a «A»');
      expect(preview.nativeElement.textContent).toContain('se creará como «B»');
    });

    it('lays out the team in a primary block and an optional support block without a ghost tooltip', async () => {
      await createComponent(Role.Director);
      fixture.detectChanges();
      http.expectOne(`${environment.apiBaseUrl}/courses?page=1&page_size=25&school_year_id=year-active`).flush(emptyPage);
      fixture.detectChanges();

      fixture.debugElement.query(By.css('[data-testid="open-create"]')).nativeElement.click();
      fixture.detectChanges();
      http.expectOne(`${environment.apiBaseUrl}/school-years?page=1`).flush({
        items: [
          { id: 'year-active', code: '2026-2027', name: 'Año Escolar 2026-2027', start_date: '2026-09-01', end_date: '2027-07-31', status: 'active' },
        ],
        page: 1,
        page_size: 50,
        total_pages: 1,
        total_items: 1,
      });
      http.expectOne(`${environment.apiBaseUrl}/academic-levels`).flush([
        { id: 'level-active', level_number: 4, name: '4.to Grado', stage: 'primary', grading_regime: 'qualitative_primary', stage_order: 2, is_active: true },
      ]);
      for (const role of ['homeroom', 'assistant', 'substitute']) {
        http
          .expectOne(
            `${environment.apiBaseUrl}/specialist-assignments/available-teachers?school_year_id=year-active&for=${role}`,
          )
          .flush([]);
      }
      fixture.detectChanges();

      const primary = fixture.debugElement.query(By.css('[data-testid="course-team-primary"]'));
      const support = primary.query(By.css('[data-testid="course-team-support"]'));
      expect(primary.query(By.css('#course-homeroom-teacher'))).not.toBeNull();
      expect(support.query(By.css('#course-homeroom-teacher'))).toBeNull();
      expect(support.query(By.css('#course-assistant-teacher'))).not.toBeNull();
      expect(support.query(By.css('#course-substitute-teacher'))).not.toBeNull();
      expect(support.nativeElement.textContent).toContain('Equipo de apoyo (opcional)');

      const dialog = fixture.debugElement.query(By.css('stl-form-dialog'));
      expect(dialog.nativeElement.getAttribute('title')).toBeNull();
      expect(dialog.query(By.css('h2')).nativeElement.textContent).toContain('Crear curso');
    });

    it('rejects a duplicated teacher in two roles without sending the POST', async () => {
      await createComponent(Role.Director);
      fixture.detectChanges();
      http.expectOne(`${environment.apiBaseUrl}/courses?page=1&page_size=25&school_year_id=year-active`).flush(emptyPage);
      fixture.detectChanges();

      fixture.debugElement.query(By.css('[data-testid="open-create"]')).nativeElement.click();
      fixture.detectChanges();
      http.expectOne(`${environment.apiBaseUrl}/school-years?page=1`).flush({
        items: [
          { id: 'year-active', code: '2026-2027', name: 'Año Escolar 2026-2027', start_date: '2026-09-01', end_date: '2027-07-31', status: 'active' },
        ],
        page: 1,
        page_size: 50,
        total_pages: 1,
        total_items: 1,
      });
      http.expectOne(`${environment.apiBaseUrl}/academic-levels`).flush([
        { id: 'level-active', level_number: 4, name: '4.to Grado', stage: 'primary', grading_regime: 'qualitative_primary', stage_order: 2, is_active: true },
      ]);
      const available = [
        {
          id: TEACHER_ID,
          employee_code: 'DOC-001',
          employee_type: 'teacher',
          first_names: 'Ada',
          last_names: 'Lovelace',
        },
      ];
      for (const role of ['homeroom', 'assistant', 'substitute']) {
        http
          .expectOne(
            `${environment.apiBaseUrl}/specialist-assignments/available-teachers?school_year_id=year-active&for=${role}`,
          )
          .flush(available);
      }
      fixture.detectChanges();

      const form = fixture.componentInstance['createForm'];
      form.patchValue({
        academic_level_id: 'level-active',
        homeroom_teacher_id: TEACHER_ID,
        assistant_teacher_id: TEACHER_ID,
      });
      http
        .expectOne(
          `${environment.apiBaseUrl}/courses?school_year_id=year-active&academic_level_id=level-active&page=1`,
        )
        .flush(emptyPage);
      fixture.detectChanges();

      expect(form.hasError('duplicateTeacher')).toBe(true);
      expect(
        fixture.debugElement.query(By.css('[data-testid="duplicate-team-error"]')),
      ).not.toBeNull();

      const htmlForm = fixture.debugElement.query(By.css('form#create-course-form'))
        .nativeElement as HTMLFormElement;
      htmlForm.requestSubmit();
      fixture.detectChanges();

      expect(form.touched).toBe(true);
      http.expectNone(`${environment.apiBaseUrl}/courses`);
    });
  });

  it('agrupa el listado por etapa y ordena Única antes que las secciones A–Z', async () => {
    await createComponent(Role.Director);
    fixture.detectChanges();
    const level = course('seed', null).academic_level;
    http.expectOne(`${environment.apiBaseUrl}/courses?page=1&page_size=25&school_year_id=year-active`).flush(
      pageOf([
        { ...course('primary-b', null), section: 'B' },
        {
          ...course('preschool-u', null),
          section: 'U',
          academic_level: { ...level, level_number: 1, name: '1.er Nivel', stage: 'preschool' },
        },
        { ...course('primary-u', null), section: 'U' },
        {
          ...course('primary-g4', null),
          section: 'A',
          academic_level: { ...level, level_number: 4, name: '4.to Grado' },
        },
      ]),
    );
    fixture.detectChanges();

    const groups = fixture.debugElement.queryAll(By.css('[data-testid^="stage-group-"]'));
    expect(groups.map((group) => group.nativeElement.getAttribute('data-testid'))).toEqual([
      'stage-group-preschool',
      'stage-group-primary',
    ]);
    expect(
      fixture.componentInstance['courseGroups']().map((group) =>
        group.courses.map((item) => `${item.academic_level.name}-${item.section}`),
      ),
    ).toEqual([
      ['1.er Nivel-U'],
      ['1er nivel-U', '1er nivel-B', '4.to Grado-A'],
    ]);
  });

  it('agrupa los niveles por etapa y los ordena dentro de cada una', async () => {
    await createComponent(Role.Director);
    fixture.detectChanges();
    http.expectOne(`${environment.apiBaseUrl}/courses?page=1&page_size=25&school_year_id=year-active`).flush(emptyPage);

    const component = fixture.componentInstance;
    component['loadCreateDependencies']();
    http
      .expectOne((r) => r.url === `${environment.apiBaseUrl}/school-years`)
      .flush({ ...emptyPage, items: [] });
    http.expectOne(`${environment.apiBaseUrl}/academic-levels`).flush([
      { id: 'g4', level_number: 4, name: '4.to Grado', stage: 'primary', grading_regime: 'qualitative_primary', stage_order: 2, is_active: true },
      { id: 'n2', level_number: 2, name: '2.do Nivel', stage: 'preschool', grading_regime: 'descriptive', stage_order: 1, is_active: true },
      { id: 'g1', level_number: 1, name: '1.er Grado', stage: 'primary', grading_regime: 'qualitative_primary', stage_order: 2, is_active: true },
      { id: 'n1', level_number: 1, name: '1.er Nivel', stage: 'preschool', grading_regime: 'descriptive', stage_order: 1, is_active: true },
    ]);

    expect(
      component['academicLevelOptions']().map((option) => [option.value, option.group]),
    ).toEqual([
      ['n1', 'Preescolar'],
      ['n2', 'Preescolar'],
      ['g1', 'Primaria'],
      ['g4', 'Primaria'],
    ]);
  });
});