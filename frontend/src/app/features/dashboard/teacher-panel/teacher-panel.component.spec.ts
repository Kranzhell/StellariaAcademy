import { ComponentFixture, TestBed } from '@angular/core/testing';
import { provideHttpClient, withInterceptors } from '@angular/common/http';
import { HttpTestingController, provideHttpClientTesting } from '@angular/common/http/testing';
import { provideRouter } from '@angular/router';
import { By } from '@angular/platform-browser';

import { Role } from '@core/auth/permissions';
import { baseUrlInterceptor } from '@core/http/base-url.interceptor';
import { SessionService } from '@core/session/session.service';
import { CourseResponse } from '@features/enrollment/enrollment.types';
import { MyScopeResponse } from '@features/grading/grading.types';
import { environment } from '@env/environment';

import { TeacherPanelComponent } from './teacher-panel.component';

const TEACHER_ID = '00000000-0000-0000-0000-0000000000b1';

const scope: MyScopeResponse = {
  stages: ['primary'],
  course_subjects: [
    {
      id: 'cs-1',
      course_id: 'course-1',
      course_section: 'A',
      subject_id: 's1',
      subject_name: 'Matemática',
      course_stage: 'primary',
      grading_regime: 'qualitative_primary',
      can_write: true,
      available_terms: [{ id: 'term-1', term_number: 1, name: 'Lapso 1' }],
    },
  ],
};

function course(homeroom: string | null, assistant: string | null = null): CourseResponse {
  return {
    id: 'course-1',
    school_year_id: 'year-1',
    academic_level_id: 'level-1',
    section: 'A',
    homeroom_teacher_id: homeroom,
    assistant_teacher_id: assistant,
    substitute_teacher_id: null,
    max_capacity: 30,
    enrolled_count: 27,
    grading_regime: 'qualitative_primary',
    school_year: null,
    academic_level: { name: '3.er Grado' } as CourseResponse['academic_level'],
    homeroom_teacher: null,
  } as unknown as CourseResponse;
}

describe('TeacherPanelComponent', () => {
  let fixture: ComponentFixture<TeacherPanelComponent>;
  let http: HttpTestingController;

  async function createComponent(
    courseFixture: CourseResponse,
    scopeFixture: MyScopeResponse = scope,
  ): Promise<void> {
    sessionStorage.clear();
    await TestBed.configureTestingModule({
      imports: [TeacherPanelComponent],
      providers: [
        provideRouter([]),
        provideHttpClient(withInterceptors([baseUrlInterceptor])),
        provideHttpClientTesting(),
      ],
    }).compileComponents();
    TestBed.inject(SessionService).start({
      token: 'jwt-fake',
      username: 'docente',
      expires_at: '2030-01-01T00:00:00Z',
      user_id: '00000000-0000-0000-0000-0000000000b0',
      employee_id: TEACHER_ID,
      email: 'docente@example.com',
      role: Role.Teacher,
    });
    fixture = TestBed.createComponent(TeacherPanelComponent);
    http = TestBed.inject(HttpTestingController);
    fixture.detectChanges();
    http.expectOne(`${environment.apiBaseUrl}/my-scope`).flush(scopeFixture);
    http.expectOne(`${environment.apiBaseUrl}/auth/current`).flush({
      user_id: '00000000-0000-0000-0000-0000000000b0',
      username: 'docente',
      email: 'docente@example.com',
      role: Role.Teacher,
      employee_id: TEACHER_ID,
      first_names: 'María Elena',
      last_names: 'López',
    });
    http
      .expectOne(`${environment.apiBaseUrl}/courses?page=1`)
      .flush({ items: [courseFixture], page: 1, page_size: 20, total_pages: 1, total_items: 1 });
    // Sin N+1: `enrolled_count` viene en el listado de cursos.
    http.expectNone((r) => r.url.startsWith(`${environment.apiBaseUrl}/enrollments`));
    fixture.detectChanges();
  }

  afterEach(() => http.verify());

  it('saluda con el nombre real del perfil docente', async () => {
    await createComponent(course(TEACHER_ID));
    expect((fixture.nativeElement as HTMLElement).textContent).toContain('Hola, María');
  });

  it('muestra Mi Curso Asignado, el número de estudiantes y el enlace a la planilla', async () => {
    await createComponent(course(TEACHER_ID));
    const panel = fixture.nativeElement as HTMLElement;
    expect(panel.textContent).toContain('Mi Curso Asignado');
    expect(fixture.debugElement.query(By.css('[data-testid="student-count"]')).nativeElement.textContent).toContain('27');
    expect(
      fixture.debugElement
        .query(By.css('[data-testid="gradebook-link"]'))
        .nativeElement.getAttribute('href'),
    ).toContain('course_subject_id=cs-1');
  });

  it('muestra Mi Especialidad cuando el docente solo tiene asignaciones', async () => {
    await createComponent(course(null));
    const panel = fixture.nativeElement as HTMLElement;
    expect(panel.textContent).toContain('Mi Especialidad');
    expect(panel.textContent).toContain('Matemática');
  });

  it('no repite el curso en las tarjetas de materias del docente guía', async () => {
    await createComponent(course(TEACHER_ID));
    const card = fixture.debugElement.query(By.css('[data-testid="gradebook-link"]'))
      .nativeElement as HTMLElement;
    expect(card.textContent).toContain('Matemática');
    expect(card.textContent).not.toContain('3.er Grado');
  });

  it('muestra solo grado y sección en las tarjetas del especialista', async () => {
    await createComponent(course(null));
    const card = fixture.debugElement.query(By.css('[data-testid="gradebook-link"]'))
      .nativeElement as HTMLElement;
    expect(card.textContent).toContain('3.er Grado «A»');
    expect(card.textContent).not.toContain('Matemática');
  });

  it('descarga los boletines PDF del curso guía con el lapso activo', async () => {
    await createComponent(course(TEACHER_ID));
    fixture.debugElement
      .query(By.css('[data-testid="download-section-pdf"]'))
      .nativeElement.click();
    const request = http.expectOne(
      (req) => req.url === `${environment.apiBaseUrl}/courses/course-1/report-cards/pdf`,
    );
    expect(request.request.method).toBe('GET');
    expect(request.request.params.get('term_id')).toBe('term-1');
    request.flush(new Blob(['%PDF-1.7'], { type: 'application/pdf' }));
    fixture.detectChanges();
  });

  it('muestra el rol de apoyo en modo lectura para auxiliares y suplentes', async () => {
    await createComponent(course(null, TEACHER_ID));
    const panel = fixture.nativeElement as HTMLElement;
    expect(panel.textContent).toContain('Rol de apoyo');
    expect(panel.textContent).toContain('no cargas notas');
  });

  it('ofrece Mi Horario en la tarjeta del docente guía', async () => {
    await createComponent(course(TEACHER_ID));
    const link = fixture.debugElement.query(By.css('[data-testid="mi-horario-link"]'));
    expect(link).not.toBeNull();
    expect(link.nativeElement.getAttribute('href')).toBe('/scheduling/schedule-slots');
    expect(link.nativeElement.querySelector('stl-icon').getAttribute('name')).toBe(
      'calendar_month',
    );
  });

  it('ofrece Mi Horario en la tarjeta del especialista', async () => {
    await createComponent(course(null));
    const link = fixture.debugElement.query(By.css('[data-testid="mi-horario-link"]'));
    expect(link).not.toBeNull();
    expect(link.nativeElement.getAttribute('href')).toBe('/scheduling/schedule-slots');
    expect(link.nativeElement.querySelector('stl-icon').getAttribute('name')).toBe(
      'calendar_month',
    );
  });

  it('prioriza el lapso abierto en el panel y en los deep-links del guía', async () => {
    const openScope: MyScopeResponse = {
      ...scope,
      course_subjects: [
        {
          ...scope.course_subjects[0],
          available_terms: [
            { id: 'term-closed', term_number: 1, name: 'Cerrado', is_open: false },
            { id: 'term-open', term_number: 2, name: 'Lapso Abierto', is_open: true },
          ],
        },
      ],
    };
    await createComponent(course(TEACHER_ID), openScope);
    expect((fixture.nativeElement as HTMLElement).textContent).toContain('Lapso Abierto');
    expect(
      fixture.debugElement
        .query(By.css('[data-testid="gradebook-link"]'))
        .nativeElement.getAttribute('href'),
    ).toContain('term_id=term-open');

    fixture.debugElement
      .query(By.css('[data-testid="download-section-pdf"]'))
      .nativeElement.click();
    const request = http.expectOne(
      (req) => req.url === `${environment.apiBaseUrl}/courses/course-1/report-cards/pdf`,
    );
    expect(request.request.params.get('term_id')).toBe('term-open');
    request.flush(new Blob(['%PDF-1.7'], { type: 'application/pdf' }));
    fixture.detectChanges();
  });
});
