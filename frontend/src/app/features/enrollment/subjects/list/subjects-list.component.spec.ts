import { ComponentFixture, TestBed } from '@angular/core/testing';
import { provideHttpClient, withInterceptors } from '@angular/common/http';
import { HttpTestingController, provideHttpClientTesting } from '@angular/common/http/testing';
import { provideRouter } from '@angular/router';
import { By } from '@angular/platform-browser';

import { SessionService } from '@core/session/session.service';
import { baseUrlInterceptor } from '@core/http/base-url.interceptor';
import { Page, SubjectResponse } from '@features/enrollment/enrollment.types';
import { environment } from '@env/environment';

import { SubjectsListComponent } from './subjects-list.component';

const subject = (id: string): SubjectResponse => ({
  id,
  code: `MAT-${id.slice(-3)}`,
  name: 'Matemáticas',
  is_specialty: false,
  report_card_order: 1,
  applies_to_preschool: false,
  applies_to_primary: true,
});

function pageOf(
  items: SubjectResponse[],
  page = 1,
  totalPages = 1,
): Page<SubjectResponse> {
  return {
    items,
    page,
    page_size: 25,
    total_pages: totalPages,
    total_items: items.length,
  };
}

const emptyPage = pageOf([]);

describe('SubjectsListComponent', () => {
  let fixture: ComponentFixture<SubjectsListComponent>;
  let http: HttpTestingController;

  async function createComponent(role: 'director' | 'teacher' = 'director'): Promise<void> {
    await TestBed.configureTestingModule({
      imports: [SubjectsListComponent],
      providers: [
        provideHttpClient(withInterceptors([baseUrlInterceptor])),
        provideHttpClientTesting(),
        provideRouter([]),
      ],
    }).compileComponents();
    TestBed.inject(SessionService).start({
      token: 'jwt-test',
      username: role,
      expires_at: '2030-01-01T00:00:00Z',
      user_id: '00000000-0000-0000-0000-000000000001',
      employee_id: null,
      email: `${role}@example.com`,
      role,
    });
    fixture = TestBed.createComponent(SubjectsListComponent);
    http = TestBed.inject(HttpTestingController);
    fixture.detectChanges();
  }

  afterEach(() => http.verify());

  it('fetches the first page on init with page/page_size', async () => {
    await createComponent();
    const req = http.expectOne(`${environment.apiBaseUrl}/subjects?page=1&page_size=25`);
    expect(req.request.method).toBe('GET');
    expect(req.request.params.get('page')).toBe('1');
    expect(req.request.params.get('page_size')).toBe('25');
    req.flush(emptyPage);
  });

  it('shows an empty state when no subjects are returned', async () => {
    await createComponent();
    http.expectOne(`${environment.apiBaseUrl}/subjects?page=1&page_size=25`).flush(emptyPage);
    fixture.detectChanges();
    expect(fixture.debugElement.query(By.css('[data-testid="empty"]'))).not.toBeNull();
  });

  it('renders one card per subject with link to the detail', async () => {
    await createComponent();
    http.expectOne(`${environment.apiBaseUrl}/subjects?page=1&page_size=25`).flush(
      pageOf([subject('00000000-0000-0000-0000-000000000001')]),
    );
    fixture.detectChanges();
    const cards = fixture.debugElement.queryAll(By.css('a[href*="/enrollment/subjects/"]'));
    expect(cards.length).toBe(1);
    expect(cards[0].nativeElement.textContent).toContain('Matemáticas');
  });

  it('shows a Load more button when total_pages is greater than page', async () => {
    await createComponent();
    http.expectOne(`${environment.apiBaseUrl}/subjects?page=1&page_size=25`).flush(
      pageOf([subject('00000000-0000-0000-0000-000000000001')], 1, 2),
    );
    fixture.detectChanges();
    expect(fixture.debugElement.query(By.css('[data-testid="load-more"]'))).not.toBeNull();
  });

  it('hides the create button for a role without SubjectManage', async () => {
    await createComponent('teacher');
    http.expectOne(`${environment.apiBaseUrl}/subjects?page=1&page_size=25`).flush(emptyPage);
    fixture.detectChanges();

    expect(fixture.debugElement.query(By.css('[data-testid="open-create"]'))).toBeNull();
  });

  it('sends the search term to the server after debounce', async () => {
    await createComponent();
    http.expectOne(`${environment.apiBaseUrl}/subjects?page=1&page_size=25`).flush(emptyPage);
    fixture.detectChanges();

    fixture.componentInstance['searchControl'].setValue('Matemáticas');
    await new Promise((resolve) => setTimeout(resolve, 350));
    fixture.detectChanges();

    const request = http.expectOne(
      (candidate) =>
        candidate.url === `${environment.apiBaseUrl}/subjects` &&
        candidate.params.get('q') === 'Matemáticas',
    );
    expect(request.request.params.get('page')).toBe('1');
    request.flush(pageOf([subject('00000000-0000-0000-0000-000000000001')]));
    fixture.detectChanges();
    expect(fixture.debugElement.queryAll(By.css('a[href*="/enrollment/subjects/"]')).length).toBe(
      1,
    );
  });

  describe('create subject dialog', () => {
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

    it('binds the footer submit to the projected form and POSTs the payload', async () => {
      await createComponent();
      http.expectOne(`${environment.apiBaseUrl}/subjects?page=1&page_size=25`).flush(emptyPage);
      fixture.detectChanges();

      fixture.debugElement.query(By.css('[data-testid="open-create"]')).nativeElement.click();
      fixture.detectChanges();

      const component = fixture.componentInstance;
      component['createForm'].patchValue({
        name: 'Biología',
        is_specialty: false,
        report_card_order: null,
      });

      const submit = fixture.debugElement.query(By.css('stl-form-dialog button[type="submit"]'))
        .nativeElement as HTMLButtonElement;
      expect(submit.getAttribute('form')).toBe('create-subject-form');

      const form = fixture.debugElement.query(By.css('form#create-subject-form'))
        .nativeElement as HTMLFormElement;
      form.requestSubmit();
      fixture.detectChanges();

      const req = http.expectOne(`${environment.apiBaseUrl}/subjects`);
      expect(req.request.method).toBe('POST');
      expect(req.request.body).toEqual({
        name: 'Biología',
        is_specialty: false,
        applies_to_preschool: false,
        applies_to_primary: true,
      });
      req.flush(subject('00000000-0000-0000-0000-000000000002'));
      fixture.detectChanges();

      expect(fixture.debugElement.query(By.css('dialog[open]'))).toBeNull();
    });

    it('sends report_card_order and the selected stages when provided', async () => {
      await createComponent();
      http.expectOne(`${environment.apiBaseUrl}/subjects?page=1&page_size=25`).flush(emptyPage);
      fixture.detectChanges();

      fixture.debugElement.query(By.css('[data-testid="open-create"]')).nativeElement.click();
      fixture.detectChanges();

      const component = fixture.componentInstance;
      component['createForm'].patchValue({
        name: 'Biología',
        is_specialty: true,
        report_card_order: 2,
        scope: {
          applies_to_preschool: true,
          applies_to_primary: true,
        },
      });

      const form = fixture.debugElement.query(By.css('form#create-subject-form'))
        .nativeElement as HTMLFormElement;
      form.requestSubmit();
      fixture.detectChanges();

      const req = http.expectOne(`${environment.apiBaseUrl}/subjects`);
      expect(req.request.body).toEqual({
        name: 'Biología',
        is_specialty: true,
        applies_to_preschool: true,
        applies_to_primary: true,
        report_card_order: 2,
      });
      req.flush(subject('00000000-0000-0000-0000-000000000003'));
    });
  });
});