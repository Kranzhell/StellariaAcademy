import { WritableSignal, signal } from '@angular/core';
import { ComponentFixture, TestBed } from '@angular/core/testing';
import { provideHttpClient, withInterceptors } from '@angular/common/http';
import { HttpTestingController, provideHttpClientTesting } from '@angular/common/http/testing';
import { Router, provideRouter } from '@angular/router';
import { of } from 'rxjs';
import { beforeEach, describe, expect, it, vi } from 'vitest';

import { Role } from '@core/auth/permissions';
import { baseUrlInterceptor } from '@core/http/base-url.interceptor';
import { SessionService } from '@core/session/session.service';
import { GradingScopeService, ScopeSubject } from '@features/grading/grading-scope.service';
import { ScheduleSlotResponse } from '@features/scheduling/scheduling.types';
import { environment } from '@env/environment';

import { MiHorarioComponent } from './mi-horario.component';

const YEAR_URL = `${environment.apiBaseUrl}/school-years?status=active&page=1&page_size=10`;
const SLOTS_URL = `${environment.apiBaseUrl}/schedule-slots?school_year_id=year-1&page=1&page_size=25`;

const activeYear = {
  items: [
    {
      id: 'year-1',
      code: '2026-2027',
      name: 'Año Escolar 2026-2027',
      start_date: '2026-09-01',
      end_date: '2027-07-31',
      status: 'active' as const,
    },
  ],
  page: 1,
  page_size: 10,
  total_pages: 1,
  total_items: 1,
};

function slot(overrides: Partial<ScheduleSlotResponse> = {}): ScheduleSlotResponse {
  return {
    id: 'slot-1',
    school_year_id: 'year-1',
    term_id: 'term-1',
    course_id: 'course-1',
    course_subject_id: 'cs-1',
    teacher_assignment_id: 'ta-1',
    teacher_employee_id: 'teacher-1',
    classroom_id: 'classroom-1',
    day_of_week: 1,
    starts_at: '09:00:00',
    ends_at: '10:00:00',
    created_at: '2026-09-01T00:00:00Z',
    updated_at: '2026-09-01T00:00:00Z',
    school_year: {
      id: 'year-1',
      code: '2026-2027',
      name: 'Año Escolar 2026-2027',
    },
    term: { id: 'term-1', term_number: 1, name: 'Primer lapso' },
    course: {
      id: 'course-1',
      section: 'A',
      school_year_id: 'year-1',
      academic_level_id: 'level-1',
      academic_level_name: '4.to Grado',
      school_year_name: 'Año Escolar 2026-2027',
    },
    course_subject: {
      id: 'cs-1',
      course_id: 'course-1',
      subject_id: 's-1',
      subject_name: 'Matemática',
    },
    teacher_assignment: {
      id: 'ta-1',
      course_subject_id: 'cs-1',
      employee_id: 'teacher-1',
      role: 'primary',
      status: 'active',
      first_names: 'Ana',
      last_names: 'Docente',
    },
    classroom: { id: 'classroom-1', code: 'A-101', name: null },
    ...overrides,
  };
}

function subject(id: string, canWrite: boolean): ScopeSubject {
  return {
    id,
    subject_id: `s-${id}`,
    label: id,
    regime: 'qualitative_primary',
    can_write: canWrite,
    via_homeroom_view: !canWrite,
    terms: [{ id: 'term-1', term_number: 1, name: 'Lapso 1' }],
  };
}

function page(items: ScheduleSlotResponse[], pageNumber = 1, totalPages = 1) {
  return {
    items,
    page: pageNumber,
    page_size: 25,
    total_pages: totalPages,
    total_items: items.length,
  };
}

describe('MiHorarioComponent', () => {
  let fixture: ComponentFixture<MiHorarioComponent>;
  let http: HttpTestingController;
  let router: Router;
  let homeroom: WritableSignal<boolean>;
  let scope: {
    isHomeroom: WritableSignal<boolean>;
    courseSubjects: ReturnType<typeof vi.fn>;
    openTermId: ReturnType<typeof vi.fn>;
  };

  beforeEach(() => {
    sessionStorage.clear();
    homeroom = signal(true);
    scope = {
      isHomeroom: homeroom,
      courseSubjects: vi.fn().mockReturnValue(of([subject('cs-1', true)])),
      openTermId: vi.fn().mockReturnValue('term-1'),
    };
    TestBed.configureTestingModule({
      imports: [MiHorarioComponent],
      providers: [
        provideRouter([]),
        provideHttpClient(withInterceptors([baseUrlInterceptor])),
        provideHttpClientTesting(),
        { provide: GradingScopeService, useValue: scope },
      ],
    });
    TestBed.inject(SessionService).start({
      token: 'jwt-fake',
      username: 'docente',
      expires_at: '2030-01-01T00:00:00Z',
      user_id: '00000000-0000-0000-0000-0000000000b0',
      employee_id: 'teacher-1',
      email: 'docente@example.com',
      role: Role.Teacher,
    });
    http = TestBed.inject(HttpTestingController);
    router = TestBed.inject(Router);
  });

  afterEach(() => http.verify());

  function start(): void {
    fixture = TestBed.createComponent(MiHorarioComponent);
    fixture.detectChanges();
    http.expectOne(YEAR_URL).flush(activeYear);
  }

  function load(items: ScheduleSlotResponse[]): void {
    start();
    http.expectOne(SLOTS_URL).flush(page(items));
    fixture.detectChanges();
  }

  it('resuelve el año activo, pagina todos los bloques y los ordena siempre', () => {
    const miercoles = slot({ id: 'slot-mie', day_of_week: 3, starts_at: '08:00:00' });
    const lunes = slot({ id: 'slot-lun', day_of_week: 1, starts_at: '11:00:00' });

    start();
    http.expectOne(SLOTS_URL).flush(page([miercoles], 1, 2));
    http
      .expectOne(`${environment.apiBaseUrl}/schedule-slots?school_year_id=year-1&page=2&page_size=25`)
      .flush(page([lunes], 2, 2));

    (fixture.nativeElement.querySelector('[data-testid="view-list"]') as HTMLButtonElement).click();
    fixture.detectChanges();
    const ids = Array.from(
      (fixture.nativeElement as HTMLElement).querySelectorAll(
        '[data-testid="list-view"] [data-testid="slot-card"]',
      ),
    ).map((card) => card.getAttribute('data-slot-id'));
    expect(ids).toEqual(['slot-lun', 'slot-mie']);
  });

  it('consulta sin filtro de año cuando no hay año activo', () => {
    fixture = TestBed.createComponent(MiHorarioComponent);
    fixture.detectChanges();
    http.expectOne(YEAR_URL).flush({ items: [], page: 1, page_size: 10, total_pages: 1, total_items: 0 });
    http
      .expectOne(`${environment.apiBaseUrl}/schedule-slots?page=1&page_size=25`)
      .flush(page([slot()]));
    fixture.detectChanges();
    expect(
      (fixture.nativeElement as HTMLElement).querySelector('[data-testid="slot-card"]'),
    ).not.toBeNull();
  });

  it('la guía ve el contexto de su sección y el badge Especialista solo en lo no escribible', () => {
    scope.courseSubjects.mockReturnValue(of([subject('cs-1', true), subject('cs-2', false)]));
    load([
      slot({ id: 'slot-propio', course_subject_id: 'cs-1' }),
      slot({
        id: 'slot-especialista',
        course_subject_id: 'cs-2',
        starts_at: '10:00:00',
        ends_at: '11:00:00',
        course_subject: {
          id: 'cs-2',
          course_id: 'course-1',
          subject_id: 's-2',
          subject_name: 'Inglés',
        },
      }),
    ]);

    expect(
      (fixture.nativeElement.querySelector('[data-testid="context-label"]') as HTMLElement).textContent,
    ).toContain('4.to Grado «A» · Año Escolar 2026-2027');
    expect(
      (fixture.nativeElement.querySelector('[data-testid="scope-note"]') as HTMLElement).textContent,
    ).toContain('tu sección y tus materias asignadas');

    const own = fixture.nativeElement.querySelector('[data-slot-id="slot-propio"]') as HTMLElement;
    const specialist = fixture.nativeElement.querySelector(
      '[data-slot-id="slot-especialista"]',
    ) as HTMLElement;
    expect(own.querySelector('[data-testid="specialist-badge"]')).toBeNull();
    expect(specialist.querySelector('[data-testid="specialist-badge"]')?.textContent).toContain(
      'Especialista',
    );
  });

  it('el especialista ve el contexto de su materia y el note de solo bloques asignados', () => {
    homeroom.set(false);
    load([slot({ course_subject_id: 'cs-1' })]);

    expect(
      (fixture.nativeElement.querySelector('[data-testid="context-label"]') as HTMLElement).textContent,
    ).toContain('Matemática · Año Escolar 2026-2027');
    expect(
      (fixture.nativeElement.querySelector('[data-testid="scope-note"]') as HTMLElement).textContent,
    ).toContain('únicamente tus bloques asignados');
  });

  it('abre la planilla con el lapso resuelto y omite term_id cuando no hay', () => {
    scope.openTermId.mockImplementation((id: string) => (id === 'cs-1' ? 'term-abierto' : null));
    const navigate = vi.spyOn(router, 'navigate').mockResolvedValue(true);
    load([
      slot({ id: 'slot-con-lapso', course_subject_id: 'cs-1' }),
      slot({
        id: 'slot-sin-lapso',
        course_subject_id: 'cs-2',
        starts_at: '10:00:00',
        ends_at: '11:00:00',
      }),
    ]);

    const buttons = fixture.nativeElement.querySelectorAll(
      '[data-testid="week-grid"] [data-testid="open-gradebook"]',
    ) as NodeListOf<HTMLButtonElement>;
    const withTerm = Array.from(buttons).find((button) => button.getAttribute('data-cs') === 'cs-1');
    const withoutTerm = Array.from(buttons).find(
      (button) => button.getAttribute('data-cs') === 'cs-2',
    );
    withTerm?.click();
    expect(navigate).toHaveBeenCalledWith(['/grading/gradebook'], {
      queryParams: { course_subject_id: 'cs-1', term_id: 'term-abierto' },
    });
    withoutTerm?.click();
    expect(navigate).toHaveBeenCalledWith(['/grading/gradebook'], {
      queryParams: { course_subject_id: 'cs-2' },
    });
  });

  it('muestra error accionable con reintento cuando falla la red (status 0)', () => {
    fixture = TestBed.createComponent(MiHorarioComponent);
    fixture.detectChanges();
    http.expectOne(YEAR_URL).error(new ProgressEvent('error'), {
      status: 0,
      statusText: 'Unknown Error',
    });
    fixture.detectChanges();

    const alert = fixture.nativeElement.querySelector('[data-testid="load-error"]') as HTMLElement;
    expect(alert.textContent).toContain('No se pudo conectar con el servidor');
    (alert.querySelector('button') as HTMLButtonElement).click();
    http.expectOne(YEAR_URL).flush(activeYear);
    http.expectOne(SLOTS_URL).flush(page([]));
    fixture.detectChanges();
    expect(fixture.nativeElement.querySelector('[data-testid="empty"]')).not.toBeNull();
  });

  it('muestra Sáb/Dom solo con datos y preselecciona el día actual en móvil', () => {
    load([
      slot({ id: 'slot-lun', day_of_week: 1 }),
      slot({ id: 'slot-sab', day_of_week: 6 }),
      slot({ id: 'slot-dom', day_of_week: 7 }),
    ]);

    const headers = Array.from(
      (fixture.nativeElement as HTMLElement).querySelectorAll(
        '[data-testid="week-grid"] thead th',
      ),
    ).map((cell) => cell.textContent?.trim());
    expect(headers).toContain('Sábado');
    expect(headers).toContain('Domingo');

    const expectedDay = new Date().getDay() || 1;
    const active = Array.from(
      (fixture.nativeElement as HTMLElement).querySelectorAll('[data-testid="day-pill"]'),
    ).find((pill) => pill.getAttribute('aria-pressed') === 'true');
    expect(active?.getAttribute('data-day')).toBe(String(expectedDay));
  });
});
