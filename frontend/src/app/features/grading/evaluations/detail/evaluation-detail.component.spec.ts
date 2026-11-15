import { ComponentFixture, TestBed } from '@angular/core/testing';
import { provideHttpClient, withInterceptors } from '@angular/common/http';
import { HttpTestingController, provideHttpClientTesting } from '@angular/common/http/testing';
import { provideRouter } from '@angular/router';
import { By } from '@angular/platform-browser';

import { baseUrlInterceptor } from '@core/http/base-url.interceptor';
import { SessionService } from '@core/session/session.service';
import { EvaluationResponse } from '@features/grading/grading.types';
import { environment } from '@env/environment';

import { EvaluationDetailComponent } from './evaluation-detail.component';

const evaluation: EvaluationResponse = {
  id: '00000000-0000-0000-0000-000000000001',
  course_subject_id: '00000000-0000-0000-0000-000000000010',
  term_id: '00000000-0000-0000-0000-000000000020',
  teacher_assignment_id: null,
  evaluation_number: 1,
  title: 'Examen 1',
  description: 'Descripción de prueba',
  status: 'published',
  weight_percentage: '30.00',
  due_on: '2026-09-01',
  published_at: '2026-08-12T00:00:00Z',
  closed_at: null,
  created_at: '2026-08-10T00:00:00Z',
  updated_at: '2026-08-12T00:00:00Z',
  course_subject: null,
  term: { id: '00000000-0000-0000-0000-000000000020', term_number: 1, name: 'Primer lapso' },
};

const weightsUrl = `${environment.apiBaseUrl}/course-subjects/${evaluation.course_subject_id}/evaluations?term_id=${evaluation.term_id}&page=1&page_size=100`;

const weightsPage = (items: EvaluationResponse[]) => ({
  items,
  page: 1,
  page_size: 100,
  total_pages: 1,
  total_items: items.length,
  via_homeroom_view: false,
});

describe('EvaluationDetailComponent', () => {
  let fixture: ComponentFixture<EvaluationDetailComponent>;
  let http: HttpTestingController;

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

  async function createComponent(id: string): Promise<void> {
    await TestBed.configureTestingModule({
      imports: [EvaluationDetailComponent],
      providers: [
        provideHttpClient(withInterceptors([baseUrlInterceptor])),
        provideHttpClientTesting(),
        provideRouter([]),
        {
          provide: SessionService,
          useValue: { hasPermission: () => true, can: () => true },
        },
      ],
    }).compileComponents();
    fixture = TestBed.createComponent(EvaluationDetailComponent);
    fixture.componentRef.setInput('id', id);
    http = TestBed.inject(HttpTestingController);
    fixture.detectChanges();
  }

  afterEach(() => http.verify());

  it('loads the evaluation by id on init', async () => {
    await createComponent(evaluation.id);
    const req = http.expectOne(`${environment.apiBaseUrl}/evaluations/${evaluation.id}`);
    expect(req.request.method).toBe('GET');
    req.flush(evaluation);
    http.expectOne(weightsUrl).flush(weightsPage([evaluation]));
    fixture.detectChanges();

    expect(fixture.debugElement.query(By.css('h1')).nativeElement.textContent).toContain('Examen 1');
    expect(fixture.nativeElement.textContent).toContain('30.00% / 100%');
  });

  it('shows a not-found state when the evaluation does not exist', async () => {
    await createComponent('00000000-0000-0000-0000-000000000999');
    http.expectOne(`${environment.apiBaseUrl}/evaluations/00000000-0000-0000-0000-000000000999`).flush(
      { error: 'not_found', message: 'evaluation not found' },
      { status: 404, statusText: 'Not Found' },
    );
    fixture.detectChanges();

    const notFound = fixture.debugElement.query(By.css('[data-testid="not-found"]'));
    expect(notFound).not.toBeNull();
    expect(notFound.nativeElement.textContent).toContain('No se encontró la evaluación');
  });

  it('does NOT show a homeroom badge (evaluations are never homeroom-view)', async () => {
    await createComponent(evaluation.id);
    http.expectOne(`${environment.apiBaseUrl}/evaluations/${evaluation.id}`).flush(evaluation);
    http.expectOne(weightsUrl).flush(weightsPage([evaluation]));
    fixture.detectChanges();
    expect(fixture.debugElement.query(By.css('[data-testid="homeroom-badge"]'))).toBeNull();
  });

  it('edits a draft evaluation and PATCHes the editable fields', async () => {
    const draft: EvaluationResponse = { ...evaluation, status: 'draft' };
    await createComponent(draft.id);
    http.expectOne(`${environment.apiBaseUrl}/evaluations/${draft.id}`).flush(draft);
    http.expectOne(weightsUrl).flush(weightsPage([draft]));
    fixture.detectChanges();

    fixture.debugElement
      .query(By.css('[data-testid="edit-evaluation"]'))
      .nativeElement.click();
    fixture.detectChanges();

    const component = fixture.componentInstance as EvaluationDetailComponent;
    component['editForm'].controls.title.setValue('Examen corregido');
    component['editForm'].controls.description.setValue('');
    component['editForm'].controls.weight_percentage.setValue(40);
    component['editForm'].controls.due_on.setValue('2026-09-15');
    component['submitEdit']();

    const request = http.expectOne(
      `${environment.apiBaseUrl}/evaluations/${draft.id}`,
    );
    expect(request.request.method).toBe('PATCH');
    expect(request.request.body).toEqual({
      title: 'Examen corregido',
      description: null,
      due_on: '2026-09-15',
      weight_percentage: 40,
    });
    request.flush({
      ...draft,
      title: 'Examen corregido',
      weight_percentage: '40.00',
      due_on: '2026-09-15',
    });
    http
      .expectOne(weightsUrl)
      .flush(weightsPage([{ ...draft, weight_percentage: '40.00' }]));
    fixture.detectChanges();

    expect(fixture.nativeElement.textContent).toContain('Examen corregido');
  });

  it('asks for confirmation before cancelling a published evaluation', async () => {
    await createComponent(evaluation.id);
    http.expectOne(`${environment.apiBaseUrl}/evaluations/${evaluation.id}`).flush(evaluation);
    http.expectOne(weightsUrl).flush(weightsPage([evaluation]));
    fixture.detectChanges();

    fixture.debugElement
      .query(By.css('[data-testid="cancel-evaluation"]'))
      .nativeElement.click();
    fixture.detectChanges();
    http.expectNone(`${environment.apiBaseUrl}/evaluations/${evaluation.id}`);
    expect(fixture.nativeElement.textContent).toContain('dejará de contar');

    const confirm = fixture.debugElement
      .queryAll(By.css('[data-testid="confirm-danger"]'))
      .find((element) =>
        (element.nativeElement.closest('dialog') as HTMLDialogElement | null)?.hasAttribute(
          'open',
        ),
      );
    expect(confirm).toBeDefined();
    confirm?.nativeElement.click();
    const request = http.expectOne(`${environment.apiBaseUrl}/evaluations/${evaluation.id}`);
    expect(request.request.method).toBe('PATCH');
    expect(request.request.body).toEqual({ status: 'cancelled' });
    request.flush({ ...evaluation, status: 'cancelled' });
    fixture.detectChanges();
  });
});
