import { ComponentFixture, TestBed } from '@angular/core/testing';
import { provideHttpClient, withInterceptors } from '@angular/common/http';
import { HttpTestingController, provideHttpClientTesting } from '@angular/common/http/testing';
import { provideRouter } from '@angular/router';
import { By } from '@angular/platform-browser';

import { Permission, Role, roleHasPermission } from '@core/auth/permissions';
import { baseUrlInterceptor } from '@core/http/base-url.interceptor';
import { SessionService } from '@core/session/session.service';
import { AcademicTermResponse, SchoolYearResponse } from '@features/academic-calendar/academic-calendar.types';
import { CurrentUserProfile } from '@features/identity/identity.types';
import { environment } from '@env/environment';

import { HomeComponent } from './home.component';

const BASE = environment.apiBaseUrl;
const YEAR: SchoolYearResponse = {
  id: '00000000-0000-0000-0000-0000000000aa',
  code: '2026-2027',
  name: 'Año Escolar 2026-2027',
  start_date: '2026-09-01',
  end_date: '2027-07-31',
  status: 'active',
  term_count: 3,
  open_terms: 1,
};

const TERMS: AcademicTermResponse[] = [
  { id: 't1', school_year_id: YEAR.id, term_number: 1, name: 'Primer Lapso', start_date: '2026-09-01', end_date: '2026-12-15', is_open: true, force_open: false },
  { id: 't2', school_year_id: YEAR.id, term_number: 2, name: 'Segundo Lapso', start_date: '2027-01-07', end_date: '2027-04-15', is_open: true, force_open: false },
  { id: 't3', school_year_id: YEAR.id, term_number: 3, name: 'Tercer Lapso', start_date: '2027-04-16', end_date: '2027-07-15', is_open: false, force_open: false },
];

function pageOf<T>(items: T[], totalItems = items.length): Record<string, unknown> {
  return { items, page: 1, page_size: 1, total_pages: 1, total_items: totalItems };
}

describe('HomeComponent', () => {
  let fixture: ComponentFixture<HomeComponent>;
  let http: HttpTestingController;
  let currentRole: Role;
  let denied: readonly Permission[];

  function profile(firstNames: string | null, role: Role): CurrentUserProfile {
    return {
      user_id: '00000000-0000-0000-0000-0000000000b0',
      username: 'maria.lopez',
      email: 'maria.lopez@stellaria.local',
      role,
      employee_id: null,
      first_names: firstNames,
      last_names: 'López',
    };
  }

  function allows(permission: Permission): boolean {
    return !denied.includes(permission) && roleHasPermission(currentRole, permission);
  }

  async function configure(
    firstNames: string | null = 'María Elena',
    role: Role = Role.Director,
    deny: readonly Permission[] = [],
  ): Promise<void> {
    sessionStorage.clear();
    currentRole = role;
    denied = deny;
    await TestBed.configureTestingModule({
      imports: [HomeComponent],
      providers: [
        provideRouter([]),
        provideHttpClient(withInterceptors([baseUrlInterceptor])),
        provideHttpClientTesting(),
      ],
    }).compileComponents();

    const session = TestBed.inject(SessionService);
    session.start({
      token: 'jwt-fake',
      username: 'maria.lopez',
      expires_at: '2030-01-01T00:00:00Z',
      user_id: '00000000-0000-0000-0000-0000000000b0',
      employee_id: null,
      email: 'maria.lopez@stellaria.local',
      role,
    });
    if (deny.length > 0) {
      const realCan = session.can.bind(session);
      vi.spyOn(session, 'can').mockImplementation((p: Permission) => !deny.includes(p) && realCan(p));
    }

    fixture = TestBed.createComponent(HomeComponent);
    http = TestBed.inject(HttpTestingController);
    fixture.detectChanges();
    http.expectOne(`${BASE}/auth/current`).flush(profile(firstNames, role));
    fixture.detectChanges();
  }

  function flushYear(items: SchoolYearResponse[]): void {
    const req = http.expectOne(
      (r) => r.url === `${BASE}/school-years` && r.params.get('status') === 'active',
    );
    expect(req.request.params.get('page')).toBe('1');
    expect(req.request.params.get('page_size')).toBe('1');
    req.flush(pageOf(items));
    fixture.detectChanges();
  }

  function flushTerms(terms: AcademicTermResponse[] = TERMS): void {
    http.expectOne(`${BASE}/school-years/${YEAR.id}/terms`).flush(terms);
    fixture.detectChanges();
  }

  function flushEnrollments(total = 14): void {
    const req = http.expectOne(
      (r) => r.url === `${BASE}/enrollments` && r.params.get('school_year_id') === YEAR.id,
    );
    expect(req.request.params.get('status')).toBe('active');
    expect(req.request.params.get('page')).toBe('1');
    expect(req.request.params.get('page_size')).toBe('1');
    req.flush(pageOf([], total));
    fixture.detectChanges();
  }

  function flushCourses(total = 7): void {
    const req = http.expectOne(
      (r) => r.url === `${BASE}/courses` && r.params.get('school_year_id') === YEAR.id,
    );
    expect(req.request.params.get('page')).toBe('1');
    expect(req.request.params.get('page_size')).toBe('1');
    req.flush(pageOf([], total));
    fixture.detectChanges();
  }

  function flushEmployees(total = 23): void {
    const req = http.expectOne(
      (r) => r.url === `${BASE}/employees` && r.params.get('employee_type') === 'teacher',
    );
    expect(req.request.params.get('page')).toBe('1');
    expect(req.request.params.get('page_size')).toBe('1');
    req.flush(pageOf([], total));
    fixture.detectChanges();
  }

  function flushUsers(total = 41): void {
    const req = http.expectOne((r) => r.url === `${BASE}/users`);
    expect(req.request.params.get('page')).toBe('1');
    expect(req.request.params.get('page_size')).toBe('1');
    req.flush(pageOf([], total));
    fixture.detectChanges();
  }

  function settleWithYear(): void {
    flushYear([YEAR]);
    flushTerms();
    flushEnrollments();
    flushCourses();
    if (allows(Permission.EmployeeRead)) flushEmployees();
    if (allows(Permission.UserRead)) flushUsers();
    fixture.detectChanges();
  }

  function settleWithoutYear(): void {
    flushYear([]);
    if (allows(Permission.EmployeeRead)) flushEmployees();
    if (allows(Permission.UserRead)) flushUsers();
    fixture.detectChanges();
  }

  afterEach(() => http.verify());

  it('saluda con el nombre real del perfil', async () => {
    await configure('María Elena');
    settleWithYear();
    expect((fixture.nativeElement as HTMLElement).textContent).toContain('Hola, María');
  });

  it('cae al alias del JWT si el perfil no trae first_names', async () => {
    await configure(null);
    settleWithYear();
    expect((fixture.nativeElement as HTMLElement).textContent).toContain('Hola, Maria');
  });

  it('muestra los KPIs reales leyendo total_items con page_size 1', async () => {
    await configure();
    settleWithYear();
    const root = fixture.nativeElement as HTMLElement;
    expect(root.querySelector('[data-testid="kpi-enrollments"]')?.textContent).toContain('14');
    expect(root.querySelector('[data-testid="kpi-courses"]')?.textContent).toContain('7');
    expect(root.querySelector('[data-testid="kpi-teachers"]')?.textContent).toContain('23');
    expect(root.querySelector('[data-testid="kpi-users"]')?.textContent).toContain('41');
  });

  it('muestra 3 chips de lapso con badge Abierto/Cerrado y acceso a Gestionar', async () => {
    await configure();
    settleWithYear();
    const root = fixture.nativeElement as HTMLElement;
    const chips = root.querySelectorAll('[data-testid="term-chip"]');
    expect(chips.length).toBe(3);
    expect(chips[0]?.textContent).toContain('Abierto');
    expect(chips[1]?.textContent).toContain('Abierto');
    expect(chips[2]?.textContent).toContain('Cerrado');
    const manage = root.querySelector('[data-testid="manage-year"]') as HTMLAnchorElement | null;
    expect(manage?.getAttribute('href')).toContain(`/academic-calendar/school-years/${YEAR.id}`);
    expect(root.querySelector('[data-testid="year-status"]')?.textContent).toContain('Vigente');
  });

  it('sin año activo avisa y no dispara llamadas con school_year_id undefined', async () => {
    await configure();
    settleWithoutYear();
    const root = fixture.nativeElement as HTMLElement;
    expect(root.querySelector('[data-testid="no-active-year"]')?.textContent).toContain(
      'No hay un año escolar activo',
    );
    http.expectNone((r) => r.url.startsWith(`${BASE}/school-years/`) && r.url.endsWith('/terms'));
    http.expectNone((r) => r.url === `${BASE}/enrollments`);
    http.expectNone((r) => r.url === `${BASE}/courses`);
    expect(root.querySelector('[data-testid="active-year"]')).toBeNull();
    // Los KPIs globales permitidos sí se cargan.
    expect(root.querySelector('[data-testid="kpi-teachers"]')?.textContent).toContain('23');
    expect(root.querySelector('[data-testid="kpi-users"]')?.textContent).toContain('41');
    expect(
      (root.querySelector('[data-testid="no-active-year"] a') as HTMLAnchorElement | null)?.getAttribute('href'),
    ).toBe('/academic-calendar/school-years');
  });

  it('oculta el KPI de Cuentas sin Permission.UserRead (Administrative)', async () => {
    await configure('María Elena', Role.Administrative);
    settleWithYear();
    const root = fixture.nativeElement as HTMLElement;
    expect(root.querySelector('[data-testid="kpi-users"]')).toBeNull();
    expect(root.querySelector('[data-testid="kpi-teachers"]')?.textContent).toContain('23');
    http.expectNone((r) => r.url === `${BASE}/users`);
  });

  it('oculta el KPI de Docentes sin Permission.EmployeeRead', async () => {
    await configure('María Elena', Role.Director, [Permission.EmployeeRead]);
    settleWithYear();
    const root = fixture.nativeElement as HTMLElement;
    expect(root.querySelector('[data-testid="kpi-teachers"]')).toBeNull();
    expect(root.querySelector('[data-testid="kpi-users"]')?.textContent).toContain('41');
    http.expectNone((r) => r.url === `${BASE}/employees`);
  });

  it('filtra accesos rápidos por permiso real y corrige Matrícula a EnrollmentRead', async () => {
    await configure('María Elena', Role.Director, [Permission.SubjectRead]);
    settleWithYear();
    const root = fixture.nativeElement as HTMLElement;
    expect(root.querySelector('a[href="/enrollment/enrollments"]')).not.toBeNull();
    expect(root.querySelector('a[href="/academic-calendar/school-years"]')).not.toBeNull();
    expect(root.querySelector('a[href="/directory/students"]')).not.toBeNull();
    expect(root.querySelector('a[href="/scheduling/schedule-slots"]')).not.toBeNull();
    expect(root.querySelector('a[href="/grading/gradebook"]')).not.toBeNull();
  });

  it('sin EnrollmentRead no muestra el acceso de Matrícula, pero sí Mi cuenta sin UserRead', async () => {
    await configure('María Elena', Role.Director, [Permission.EnrollmentRead, Permission.UserRead]);
    settleWithYear();
    const root = fixture.nativeElement as HTMLElement;
    expect(root.querySelector('a[href="/enrollment/enrollments"]')).toBeNull();
    expect(root.querySelector('a[href="/identity/account"]')).not.toBeNull();
  });

  it('muestra error LAN accionable con reintento', async () => {
    await configure();
    http
      .expectOne((r) => r.url === `${BASE}/school-years` && r.params.get('status') === 'active')
      .error(new ProgressEvent('error'), { status: 0, statusText: 'Unknown Error' });
    fixture.detectChanges();
    const root = fixture.nativeElement as HTMLElement;
    expect(root.querySelector('[data-testid="dashboard-error"]')?.textContent).toContain(
      'No se pudo conectar con el servidor del plantel',
    );
    const retry = root.querySelector('[data-testid="dashboard-retry"]') as HTMLButtonElement | null;
    expect(retry).not.toBeNull();
    retry?.click();
    fixture.detectChanges();
    flushYear([YEAR]);
    flushTerms();
    flushEnrollments();
    flushCourses();
    flushEmployees();
    flushUsers();
    expect(root.querySelector('[data-testid="kpi-courses"]')?.textContent).toContain('7');
  });
});
