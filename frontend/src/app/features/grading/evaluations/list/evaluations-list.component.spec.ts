import { ComponentFixture, TestBed } from '@angular/core/testing';
import { provideHttpClient, withInterceptors } from '@angular/common/http';
import { HttpTestingController, provideHttpClientTesting } from '@angular/common/http/testing';
import { provideRouter } from '@angular/router';
import { By } from '@angular/platform-browser';

import { baseUrlInterceptor } from '@core/http/base-url.interceptor';
import { EvaluationResponse, Page } from '@features/grading/grading.types';
import { environment } from '@env/environment';

import { EvaluationsListComponent } from './evaluations-list.component';

const evaluation = (id: string, title: string): EvaluationResponse => ({
  id,
  course_subject_id: '00000000-0000-0000-0000-000000000001',
  term_id: '00000000-0000-0000-0000-000000000002',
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

const emptyPage: Page<EvaluationResponse> = { items: [], next_cursor: null };

describe('EvaluationsListComponent', () => {
  let fixture: ComponentFixture<EvaluationsListComponent>;
  let http: HttpTestingController;
  let initialRequest: import('@angular/common/http/testing').TestRequest;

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
    fixture = TestBed.createComponent(EvaluationsListComponent);
    http = TestBed.inject(HttpTestingController);
    fixture.detectChanges();
    initialRequest = http.expectOne(`${environment.apiBaseUrl}/evaluations`);
  }

  afterEach(() => http.verify());

  it('fetches the first page on init without query params', async () => {
    await createComponent();
    expect(initialRequest.request.method).toBe('GET');
    expect(initialRequest.request.params.has('cursor')).toBe(false);
    initialRequest.flush(emptyPage);
  });

  it('shows an empty state when no evaluations are returned', async () => {
    await createComponent();
    initialRequest.flush(emptyPage);
    fixture.detectChanges();
    const empty = fixture.debugElement.query(By.css('[data-testid="empty"]'));
    expect(empty).not.toBeNull();
  });

  it('renders one card per evaluation with link to the detail', async () => {
    await createComponent();
    initialRequest.flush({
      items: [evaluation('00000000-0000-0000-0000-000000000001', 'Examen 1')],
      next_cursor: null,
    });
    fixture.detectChanges();
    const cards = fixture.debugElement.queryAll(By.css('a[href*="/grading/evaluations/"]'));
    expect(cards.length).toBe(1);
    expect(cards[0].nativeElement.textContent).toContain('Examen 1');
  });

  it('shows a Load more button when next_cursor is non-null', async () => {
    await createComponent();
    initialRequest.flush({
      items: [evaluation('00000000-0000-0000-0000-000000000001', 'Examen 1')],
      next_cursor: 'opaque-token',
    });
    fixture.detectChanges();
    expect(fixture.debugElement.query(By.css('[data-testid="load-more"]'))).not.toBeNull();
  });

  it('hides the Load more button when next_cursor is null', async () => {
    await createComponent();
    initialRequest.flush({
      items: [evaluation('00000000-0000-0000-0000-000000000001', 'Examen 1')],
      next_cursor: null,
    });
    fixture.detectChanges();
    expect(fixture.debugElement.query(By.css('[data-testid="load-more"]'))).toBeNull();
  });

  describe('create evaluation modal', () => {
    function expectCreateDependencies(): void {
      http.expectOne(`${environment.apiBaseUrl}/school-years?page=1&page_size=50`).flush({ items: [], page: 1, page_size: 50, total_pages: 0, total_items: 0 });
      http
        .expectOne(`${environment.apiBaseUrl}/courses?page=1&page_size=100`)
        .flush({ items: [], page: 1, page_size: 100, total_pages: 1, total_items: 0 });
    }

    it('opens the dialog when the create button is clicked', async () => {
      await createComponent();
      initialRequest.flush(emptyPage);
      fixture.detectChanges();

      fixture.debugElement.query(By.css('[data-testid="open-create"]')).nativeElement.click();
      fixture.detectChanges();

      expect(fixture.debugElement.query(By.css('dialog[open]'))).not.toBeNull();
      expect(fixture.debugElement.query(By.css('[data-testid="wizard-next"]'))).not.toBeNull();
      expectCreateDependencies();
    });

    it('blocks advancement at step 0 when required fields are empty', async () => {
      await createComponent();
      initialRequest.flush(emptyPage);
      fixture.detectChanges();

      fixture.debugElement.query(By.css('[data-testid="open-create"]')).nativeElement.click();
      fixture.detectChanges();
      expectCreateDependencies();

      fixture.debugElement.query(By.css('[data-testid="wizard-next"]')).nativeElement.click();
      fixture.detectChanges();

      const component = fixture.componentInstance as EvaluationsListComponent;
      expect(component['currentStep']()).toBe(0);
      expect(component['createForm'].controls.school_year_id.touched).toBe(true);
    });

    it('Atrás is disabled on step 0', async () => {
      await createComponent();
      initialRequest.flush(emptyPage);
      fixture.detectChanges();

      fixture.debugElement.query(By.css('[data-testid="open-create"]')).nativeElement.click();
      fixture.detectChanges();
      expectCreateDependencies();

      const prev = fixture.debugElement.query(By.css('[data-testid="wizard-prev"]'))
        .nativeElement as HTMLButtonElement;
      expect(prev.disabled).toBe(true);
    });
  });
});
