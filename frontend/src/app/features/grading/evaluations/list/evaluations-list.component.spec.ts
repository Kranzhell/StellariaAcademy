import { ComponentFixture, TestBed } from '@angular/core/testing';
import { provideHttpClient, withInterceptors } from '@angular/common/http';
import { HttpTestingController, provideHttpClientTesting } from '@angular/common/http/testing';
import { provideRouter, Router } from '@angular/router';
import { By } from '@angular/platform-browser';
import { vi } from 'vitest';

import { Permission } from '@core/auth/permissions';
import { SessionService } from '@core/session/session.service';
import { baseUrlInterceptor } from '@core/http/base-url.interceptor';
import { CourseResponse } from '@features/enrollment/enrollment.types';
import { EvaluationResponse, GradingPage } from '@features/grading/grading.types';
import { environment } from '@env/environment';

import { EvaluationsListComponent } from './evaluations-list.component';

const course: CourseResponse = {
  id: 'course-1',
  school_year_id: 'year-1',
  academic_level_id: 'level-1',
  section: 'A',
  homeroom_teacher_id: null,
  homeroom_teacher: null,
  max_capacity: 30,
  grading_regime: 'quantitative_1_20',
  school_year: null,
  academic_level: {
    id: 'level-1',
    level_number: 3,
    name: '3.er Año',
    stage: 'high_school',
    grading_regime: 'quantitative_1_20',
  },
};

const evaluation = (id: string, title: string): EvaluationResponse => ({
  id,
  course_subject_id: 'cs-1',
  term_id: 'term-1',
  teacher_assignment_id: null,
  evaluation_number: 1,
  title,
  description: null,
  status: 'draft',
  weight_percentage: '30.00',
  due_on: null,
  published_at: null,
  closed_at: null,
  created_at: '2026-08-12T00:00:00Z',
  updated_at: '2026-08-12T00:00:00Z',
  course_subject: null,
  term: null,
});

const page = (
  items: EvaluationResponse[],
  current = 1,
  total = 1,
): GradingPage<EvaluationResponse> => ({
  items,
  page: current,
  page_size: 20,
  total_pages: total,
  total_items: items.length,
  via_homeroom_view: false,
});

describe('EvaluationsListComponent', () => {
  let fixture: ComponentFixture<EvaluationsListComponent>;
  let http: HttpTestingController;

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

  async function createComponent(): Promise<void> {
    await TestBed.configureTestingModule({
      imports: [EvaluationsListComponent],
      providers: [
        provideHttpClient(withInterceptors([baseUrlInterceptor])),
        provideHttpClientTesting(),
        provideRouter([]),
      ],
    }).compileComponents();
    const session = TestBed.inject(SessionService);
    session.start({
      token: 'jwt-test',
      username: 'director',
      expires_at: '2030-01-01T00:00:00Z',
      user_id: '00000000-0000-0000-0000-000000000001',
      employee_id: null,
      email: 'director@example.com',
      role: 'director',
    });
    // Listado legacy: se retira en el siguiente bloque. Mientras tanto se
    // fuerza el permiso de alta para cubrir el diálogo con permisos de oficina.
    vi.spyOn(session, 'can').mockImplementation(
      (permission) =>
        permission === Permission.EvaluationManage || session.hasPermission(permission),
    );
    fixture = TestBed.createComponent(EvaluationsListComponent);
    http = TestBed.inject(HttpTestingController);
    fixture.detectChanges();
    http
      .expectOne(`${environment.apiBaseUrl}/school-years?page=1`)
      .flush({ items: [], page: 1, page_size: 50, total_pages: 0, total_items: 0 });
    http
      .expectOne(`${environment.apiBaseUrl}/courses?page=1`)
      .flush({
        items: [course],
        page: 1,
        page_size: 100,
        total_pages: 1,
        total_items: 1,
      });
  }

  async function selectContext(): Promise<void> {
    const component = fixture.componentInstance as EvaluationsListComponent;
    component['filterForm'].controls.course_id.setValue('course-1');
    http
      .expectOne(`${environment.apiBaseUrl}/courses/course-1/subjects?page=1`)
      .flush({
        items: [
          {
            id: 'cs-1',
            subject: { id: 'subject-1', name: 'Matemática' },
            grading_regime: 'qualitative_primary',
          },
        ],
        page: 1,
        page_size: 100,
        total_pages: 1,
        total_items: 1,
      });
    http
      .expectOne(`${environment.apiBaseUrl}/school-years/year-1/terms`)
      .flush([
        { id: 'term-1', term_number: 1, name: 'Primer Lapso', is_open: true },
      ]);
    component['filterForm'].controls.course_subject_id.setValue('cs-1');
  }

  afterEach(() => http.verify());

  it('does not request evaluations until a course subject is selected', async () => {
    await createComponent();
    http.expectNone(`${environment.apiBaseUrl}/course-subjects/cs-1/evaluations`);
    fixture.detectChanges();
    expect(
      fixture.debugElement.query(By.css('[data-testid="select-context"]')),
    ).not.toBeNull();
  });

  it('requests evaluations for the selected course subject and renders cards', async () => {
    await createComponent();
    await selectContext();
    const request = http.expectOne(
      `${environment.apiBaseUrl}/course-subjects/cs-1/evaluations?page=1&page_size=20`,
    );
    expect(request.request.method).toBe('GET');
    request.flush(page([evaluation('eval-1', 'Examen 1')]));
    fixture.detectChanges();

    const cards = fixture.debugElement.queryAll(By.css('a[href*="/grading/evaluations/"]'));
    expect(cards.length).toBe(1);
    expect(cards[0].nativeElement.textContent).toContain('Examen 1');
    // Primaria no pondera: el peso de la evaluación no se muestra.
    expect(cards[0].nativeElement.textContent).not.toContain('30.00%');
  });

  it('shows the weight badge only for the quantitative regime', async () => {
    await createComponent();
    const component = fixture.componentInstance as EvaluationsListComponent;
    component['filterForm'].controls.course_id.setValue('course-1');
    http
      .expectOne(`${environment.apiBaseUrl}/courses/course-1/subjects?page=1`)
      .flush({
        items: [
          {
            id: 'cs-1',
            subject: { id: 'subject-1', name: 'Matemática' },
            grading_regime: 'quantitative_1_20',
          },
        ],
        page: 1,
        page_size: 100,
        total_pages: 1,
        total_items: 1,
      });
    http
      .expectOne(`${environment.apiBaseUrl}/school-years/year-1/terms`)
      .flush([
        { id: 'term-1', term_number: 1, name: 'Primer Lapso', is_open: true },
      ]);
    component['filterForm'].controls.course_subject_id.setValue('cs-1');
    http
      .expectOne(
        `${environment.apiBaseUrl}/course-subjects/cs-1/evaluations?page=1&page_size=20`,
      )
      .flush(page([evaluation('eval-1', 'Examen 1')]));
    fixture.detectChanges();

    const card = fixture.debugElement.query(By.css('a[href*="/grading/evaluations/"]'));
    expect(card.nativeElement.textContent).toContain('30.00%');
  });

  it('shows an empty state when the course subject has no evaluations', async () => {
    await createComponent();
    await selectContext();
    http
      .expectOne(
        `${environment.apiBaseUrl}/course-subjects/cs-1/evaluations?page=1&page_size=20`,
      )
      .flush(page([]));
    fixture.detectChanges();
    expect(fixture.debugElement.query(By.css('[data-testid="empty"]'))).not.toBeNull();
  });

  it('shows a Load more button while more pages remain', async () => {
    await createComponent();
    await selectContext();
    http
      .expectOne(
        `${environment.apiBaseUrl}/course-subjects/cs-1/evaluations?page=1&page_size=20`,
      )
      .flush(page([evaluation('eval-1', 'Examen 1')], 1, 2));
    fixture.detectChanges();
    expect(fixture.debugElement.query(By.css('[data-testid="load-more"]'))).not.toBeNull();
  });

  it('hides the Load more button on the last page', async () => {
    await createComponent();
    await selectContext();
    http
      .expectOne(
        `${environment.apiBaseUrl}/course-subjects/cs-1/evaluations?page=1&page_size=20`,
      )
      .flush(page([evaluation('eval-1', 'Examen 1')], 1, 1));
    fixture.detectChanges();
    expect(fixture.debugElement.query(By.css('[data-testid="load-more"]'))).toBeNull();
  });

  describe('create evaluation dialog', () => {
    it('opens a single-step dialog with every field visible', async () => {
      await createComponent();
      fixture.detectChanges();
      fixture.debugElement.query(By.css('[data-testid="open-create"]')).nativeElement.click();
      fixture.detectChanges();
      expect(fixture.debugElement.query(By.css('dialog[open]'))).not.toBeNull();
      for (const id of [
        'eval-school-year',
        'eval-course',
        'eval-course-subject',
        'eval-term',
        'eval-title',
        'eval-auto-publish',
      ]) {
        expect(fixture.nativeElement.querySelector(`#${id}`)).not.toBeNull();
      }
      expect(fixture.debugElement.query(By.css('[data-testid="wizard-next"]'))).toBeNull();
    });

    it('marks touched and focuses the first invalid field on submit', async () => {
      await createComponent();
      fixture.debugElement.query(By.css('[data-testid="open-create"]')).nativeElement.click();
      fixture.detectChanges();

      const submit = fixture.nativeElement.querySelector(
        'button[type="submit"][form="create-evaluation-form"]',
      ) as HTMLButtonElement;
      submit.click();
      fixture.detectChanges();

      const component = fixture.componentInstance as EvaluationsListComponent;
      expect(component['createForm'].controls.school_year_id.touched).toBe(true);
      expect(fixture.nativeElement.querySelector('#eval-school-year')).toBe(
        (fixture.nativeElement as HTMLElement).ownerDocument.activeElement,
      );
      http.expectNone(`${environment.apiBaseUrl}/evaluations`);
    });
  });

  it('persiste el contexto de los filtros en query params', async () => {
    await createComponent();
    const navigate = vi.spyOn(TestBed.inject(Router), 'navigate').mockResolvedValue(true);
    await selectContext();
    http
      .expectOne(`${environment.apiBaseUrl}/course-subjects/cs-1/evaluations?page=1&page_size=20`)
      .flush(page([]));

    const queryParams = (
      navigate.mock.calls.at(-1)?.[1] as { queryParams?: Record<string, string | null> } | undefined
    )?.queryParams;
    expect(queryParams?.['course_id']).toBe('course-1');
    expect(queryParams?.['course_subject_id']).toBe('cs-1');
  });
});
