import { ComponentFixture, TestBed } from '@angular/core/testing';
import { provideHttpClient, withInterceptors } from '@angular/common/http';
import { HttpTestingController, provideHttpClientTesting } from '@angular/common/http/testing';
import { provideRouter } from '@angular/router';
import { By } from '@angular/platform-browser';
import { afterEach, beforeEach, describe, expect, it } from 'vitest';

import { Role } from '@core/auth/permissions';
import { baseUrlInterceptor } from '@core/http/base-url.interceptor';
import { SessionService } from '@core/session/session.service';
import { EmployeeResponse, Page } from '@features/directory/directory.types';
import { TemporaryPasswordResponse, UserPage, UserResponse } from '@features/identity/identity.types';
import { environment } from '@env/environment';

import { UsersComponent } from './users.component';

const api = environment.apiBaseUrl;

const user = (overrides: Partial<UserResponse> = {}): UserResponse => ({
  user_id: 'u-1',
  username: 'ada.lovelace',
  email: 'ada@test.edu',
  status: 'active',
  employee_id: 'emp-1',
  created_at: '2026-01-01T00:00:00Z',
  employee_name: 'Ada Lovelace',
  role: 'teacher',
  must_change_password: false,
  ...overrides,
});

const withTemporary = (overrides: Partial<UserResponse> = {}): TemporaryPasswordResponse => ({
  ...user(overrides),
  temporary_password: 'Stellaria4829',
});

const employee = (overrides: Partial<EmployeeResponse> = {}): EmployeeResponse => ({
  id: 'emp-2',
  person_id: 'p-2',
  employee_code: 'EMP-002',
  employee_type: 'teacher',
  position: null,
  specialty: null,
  hired_on: null,
  ended_on: null,
  person: {
    id: 'p-2',
    first_names: 'Grace',
    last_names: 'Hopper',
    document_type: 'V',
    document_number: '12345678',
    birth_date: null,
    gender: 'female',
    address: null,
    phone: null,
    email: 'grace@test.edu',
  },
  has_user: false,
  user_active: false,
  ...overrides,
});

const userPage = (
  items: UserResponse[],
  page = 1,
  totalPages = 1,
  totalItems = items.length,
): UserPage => ({ items, page, page_size: 25, total_pages: totalPages, total_items: totalItems });

const employeePage = (items: EmployeeResponse[]): Page<EmployeeResponse> => ({
  items,
  page: 1,
  page_size: 100,
  total_pages: 1,
  total_items: items.length,
});

describe('UsersComponent', () => {
  let fixture: ComponentFixture<UsersComponent>;
  let http: HttpTestingController;

  async function createComponent(role: Role = Role.Director): Promise<void> {
    await TestBed.configureTestingModule({
      imports: [UsersComponent],
      providers: [
        provideHttpClient(withInterceptors([baseUrlInterceptor])),
        provideHttpClientTesting(),
        provideRouter([]),
      ],
    }).compileComponents();

    sessionStorage.clear();
    TestBed.inject(SessionService).start({
      token: 'jwt-test',
      username: role,
      expires_at: '2030-01-01T00:00:00Z',
      user_id: '00000000-0000-0000-0000-000000000001',
      employee_id: null,
      email: `${role}@example.com`,
      role,
    });
    fixture = TestBed.createComponent(UsersComponent);
    http = TestBed.inject(HttpTestingController);
    fixture.detectChanges();
  }

  function firstRequest(): import('@angular/common/http/testing').TestRequest {
    return http.expectOne(`${api}/users?page=1&page_size=25`);
  }

  function flushInitial(items: UserResponse[] = [user()]): void {
    firstRequest().flush(userPage(items));
    fixture.detectChanges();
  }

  function query(selector: string) {
    return fixture.debugElement.query(By.css(selector));
  }

  function queryAll(selector: string) {
    return fixture.debugElement.queryAll(By.css(selector));
  }

  /** Abre el alta y resuelve la única petición del directorio (fetchAllPages). */
  function openCreate(employees: EmployeeResponse[] = [employee()]): void {
    query('[data-testid="open-create"]').nativeElement.click();
    fixture.detectChanges();
    const req = http.expectOne(
      (r) => r.method === 'GET' && r.url === `${api}/employees`,
    );
    expect(req.request.params.get('page')).toBe('1');
    expect(req.request.params.get('page_size')).toBe('100');
    req.flush(employeePage(employees));
    fixture.detectChanges();
  }

  function submitOpenDialog(): void {
    query('dialog[open] button[type="submit"]').nativeElement.click();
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

  afterEach(() => {
    http.verify();
  });

  it('carga la primera página con page/page_size y pinta la tabla', async () => {
    await createComponent();
    const initial = firstRequest();
    expect(initial.request.method).toBe('GET');
    initial.flush(
      userPage([
        user(),
        user({
          user_id: 'u-2',
          username: 'grace.hopper',
          email: 'grace@test.edu',
          employee_name: null,
          role: null,
          status: 'blocked',
        }),
      ]),
    );
    fixture.detectChanges();

    const rows = queryAll('[data-testid="user-row"]');
    expect(rows.length).toBe(2);
    expect(rows[0].nativeElement.textContent).toContain('ada.lovelace');
    expect(rows[0].nativeElement.textContent).toContain('ada@test.edu');
    expect(rows[0].nativeElement.textContent).toContain('Ada Lovelace');
    expect(rows[0].nativeElement.textContent).toContain('01/01/2026');
    expect(query('[data-testid="role-badge"]').nativeElement.textContent).toContain('Docente');
    expect(query('[data-testid="status-badge"]').nativeElement.textContent).toContain('Activa');
    expect(rows[1].nativeElement.textContent).toContain('Sin empleado');
    expect(rows[1].nativeElement.textContent).toContain('—');
    expect(query('[data-testid="pagination-summary"]').nativeElement.textContent).toContain(
      'Página 1 de 1 · 2 cuentas',
    );
  });

  it('envía q (con debounce) y status al servidor, no al cliente', async () => {
    await createComponent();
    flushInitial([]);

    fixture.componentInstance['searchControl'].setValue('Ada');
    await new Promise((resolve) => setTimeout(resolve, 350));
    fixture.detectChanges();

    const searched = http.expectOne((r) => r.url === `${api}/users`);
    expect(searched.request.params.get('q')).toBe('Ada');
    expect(searched.request.params.get('page')).toBe('1');
    searched.flush(userPage([]));
    fixture.detectChanges();

    fixture.componentInstance['statusControl'].setValue('blocked');
    fixture.detectChanges();
    const filtered = http.expectOne((r) => r.url === `${api}/users`);
    expect(filtered.request.params.get('status')).toBe('blocked');
    expect(filtered.request.params.get('q')).toBe('Ada');
    filtered.flush(userPage([]));
    fixture.detectChanges();

    expect(query('[data-testid="no-matches"]')).not.toBeNull();
  });

  it('deshabilita y marca los empleados que ya tienen cuenta', async () => {
    await createComponent();
    flushInitial();
    openCreate([
      employee({ id: 'emp-1', has_user: true, user_active: true }),
      employee(),
    ]);

    const options = queryAll('[data-testid="employee-option"]');
    expect(options.length).toBe(2);
    expect(options[0].nativeElement.disabled).toBe(true);
    expect(options[0].nativeElement.textContent).toContain('Ya tiene cuenta');
    expect(options[1].nativeElement.disabled).toBe(false);

    fixture.componentInstance['selectEmployee'](
      employee({ id: 'emp-1', has_user: true }),
    );
    fixture.detectChanges();
    expect(query('[data-testid="selected-employee"]')).toBeNull();
    expect(query('dialog [role="alert"]')).toBeNull();
  });

  it('recorre todas las páginas del directorio: el alta no trunca en 100', async () => {
    await createComponent();
    flushInitial();
    query('[data-testid="open-create"]').nativeElement.click();
    fixture.detectChanges();

    const first = http.expectOne((r) => r.url === `${api}/employees`);
    first.flush({
      items: [employee({ id: 'emp-2' })],
      page: 1,
      page_size: 100,
      total_pages: 2,
      total_items: 2,
    });
    fixture.detectChanges();

    const second = http.expectOne((r) => r.url === `${api}/employees`);
    expect(second.request.params.get('page')).toBe('2');
    second.flush({
      items: [employee({ id: 'emp-3' })],
      page: 2,
      page_size: 100,
      total_pages: 2,
      total_items: 2,
    });
    fixture.detectChanges();

    expect(queryAll('[data-testid="employee-option"]').length).toBe(2);
  });

  it('crea la cuenta con el payload correcto tras seleccionar un empleado', async () => {
    await createComponent();
    flushInitial();
    openCreate([
      employee({ id: 'emp-1', has_user: true }),
      employee(),
    ]);

    queryAll('[data-testid="employee-option"]')[1].nativeElement.click();
    fixture.detectChanges();
    expect(query('[data-testid="selected-employee"]').nativeElement.textContent).toContain(
      'Grace Hopper',
    );

    const component = fixture.componentInstance;
    expect(component['createForm'].controls.employee_id.value).toBe('emp-2');
    expect(component['createForm'].controls.username.value).toBe('grace.hopper');
    component['createForm'].patchValue({
      username: 'grace.hopper',
      email: 'grace@test.edu',
    });
    fixture.detectChanges();

    submitOpenDialog();
    const req = http.expectOne(`${api}/users`);
    expect(req.request.method).toBe('POST');
    expect(req.request.body).toEqual({
      employee_id: 'emp-2',
      username: 'grace.hopper',
      email: 'grace@test.edu',
    });
    req.flush(withTemporary({ username: 'grace.hopper' }));
    fixture.detectChanges();

    expect(query('[data-testid="temporary-password"]').nativeElement.textContent).toContain(
      'Stellaria4829',
    );
    query('[data-testid="temporary-password-done"]').nativeElement.click();
    fixture.detectChanges();
    firstRequest().flush(userPage([user({ username: 'grace.hopper' })]));
    fixture.detectChanges();
    expect(query('dialog[open]')).toBeNull();
  });

  it('muestra un mensaje claro ante el 409 username_taken', async () => {
    await createComponent();
    flushInitial();
    openCreate();
    queryAll('[data-testid="employee-option"]')[0].nativeElement.click();
    fixture.componentInstance['createForm'].patchValue({
      username: 'ada.lovelace',
      email: 'ada@test.edu',
    });
    fixture.detectChanges();

    submitOpenDialog();
    http
      .expectOne(`${api}/users`)
      .flush(
        { error: 'username_taken', description: 'username taken' },
        { status: 409, statusText: 'Conflict' },
      );
    fixture.detectChanges();

    expect(query('dialog [role="alert"]').nativeElement.textContent).toContain(
      'ya está en uso',
    );
    expect(query('dialog[open]')).not.toBeNull();
  });

  it('muestra un mensaje accionable de LAN cuando no hay respuesta HTTP', async () => {
    await createComponent();
    flushInitial();
    openCreate();
    queryAll('[data-testid="employee-option"]')[0].nativeElement.click();
    fixture.componentInstance['createForm'].patchValue({
      username: 'grace.hopper',
      email: 'grace@test.edu',
    });
    fixture.detectChanges();

    submitOpenDialog();
    http
      .expectOne(`${api}/users`)
      .error(new ProgressEvent('error'), { status: 0, statusText: 'Unknown Error' });
    fixture.detectChanges();

    expect(query('dialog [role="alert"]').nativeElement.textContent).toContain('red local');
  });

  it('genera una clave temporal al restablecer, sin pedir contraseña', async () => {
    await createComponent();
    flushInitial();

    query('[data-testid="reset-password"]').nativeElement.click();
    fixture.detectChanges();
    expect(query('[data-testid="lan-note"]').nativeElement.textContent).toContain(
      'deberá cambiarla al entrar',
    );

    fixture.componentInstance['submitReset']();
    fixture.detectChanges();

    const req = http.expectOne(`${api}/users/u-1/reset-password`);
    expect(req.request.method).toBe('POST');
    expect(req.request.body).toBeNull();
    req.flush(withTemporary());
    fixture.detectChanges();
    expect(query('[data-testid="temporary-password"]').nativeElement.textContent).toContain(
      'Stellaria4829',
    );
    query('[data-testid="temporary-password-done"]').nativeElement.click();
    fixture.detectChanges();
    firstRequest().flush(userPage([user()]));
    fixture.detectChanges();
    expect(query('dialog[open]')).toBeNull();
  });

  it('muestra el badge Pendiente de cambio y bloquea un segundo reset', async () => {
    await createComponent();
    flushInitial([user({ must_change_password: true })]);
    fixture.detectChanges();
    expect(query('[data-testid="pending-change-badge"]').nativeElement.textContent).toContain(
      'Pendiente de cambio',
    );

    query('[data-testid="reset-password"]').nativeElement.click();
    fixture.detectChanges();
    fixture.componentInstance['submitReset']();
    fixture.detectChanges();
    expect(query('dialog[open] [role="alert"]').nativeElement.textContent).toContain(
      'cambio de contraseña pendiente',
    );
    http.expectNone(`${api}/users/u-1/reset-password`);
  });

  it('pinta tarjetas móviles con los mismos datos y acción', async () => {
    await createComponent();
    flushInitial([
      user({ employee_name: null, role: null, status: 'inactive' }),
    ]);

    const cards = queryAll('[data-testid="user-card"]');
    expect(cards.length).toBe(1);
    expect(cards[0].nativeElement.textContent).toContain('ada.lovelace');
    expect(cards[0].nativeElement.textContent).toContain('Sin empleado');
    expect(cards[0].nativeElement.textContent).toContain('Inactiva');
    expect(query('[data-testid="card-reset-password"]')).not.toBeNull();
  });

  it('oculta las acciones de gestión sin UserManage', async () => {
    await createComponent(Role.Teacher);
    flushInitial();

    expect(query('[data-testid="open-create"]')).toBeNull();
    expect(query('[data-testid="reset-password"]')).toBeNull();
    expect(query('[data-testid="card-reset-password"]')).toBeNull();
  });

  it('navega a la página siguiente con su parámetro en servidor', async () => {
    await createComponent();
    firstRequest().flush(userPage([user()], 1, 2, 30));
    fixture.detectChanges();

    query('[data-testid="next-page"]').nativeElement.click();
    const req = http.expectOne((r) => r.url === `${api}/users`);
    expect(req.request.params.get('page')).toBe('2');
    expect(req.request.params.get('page_size')).toBe('25');
    req.flush(userPage([user({ user_id: 'u-2' })], 2, 2, 30));
    fixture.detectChanges();
    expect(query('[data-testid="pagination-summary"]').nativeElement.textContent).toContain(
      'Página 2 de 2 · 30 cuentas',
    );
  });
});
