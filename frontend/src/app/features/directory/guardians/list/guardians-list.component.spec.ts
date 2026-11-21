import { ComponentFixture, TestBed } from '@angular/core/testing';
import { provideHttpClient, withInterceptors } from '@angular/common/http';
import { HttpTestingController, provideHttpClientTesting } from '@angular/common/http/testing';
import { provideRouter } from '@angular/router';
import { By } from '@angular/platform-browser';

import { SessionService } from '@core/session/session.service';
import { baseUrlInterceptor } from '@core/http/base-url.interceptor';
import { GuardianResponse, Page } from '@features/directory/directory.types';
import { environment } from '@env/environment';

import { GuardiansListComponent } from './guardians-list.component';

const guardian = (id: string, occupation: string | null): GuardianResponse => ({
  id,
  person_id: '00000000-0000-0000-0000-000000000010',
  occupation,
  person: {
    id: '00000000-0000-0000-0000-000000000010',
    first_names: 'Ana',
    last_names: 'Lovelace',
    document_type: null,
    document_number: null,
    birth_date: null,
    gender: 'female',
    address: null,
    phone: null,
    email: null,
  },
});

function pageOf(
  items: GuardianResponse[],
  page = 1,
  totalPages = 1,
): Page<GuardianResponse> {
  return {
    items,
    page,
    page_size: 25,
    total_pages: totalPages,
    total_items: items.length,
  };
}

const emptyPage = pageOf([]);

describe('GuardiansListComponent', () => {
  let fixture: ComponentFixture<GuardiansListComponent>;
  let http: HttpTestingController;
  let initialRequest: import('@angular/common/http/testing').TestRequest;

  async function createComponent(): Promise<void> {
    await TestBed.configureTestingModule({
      imports: [GuardiansListComponent],
      providers: [
        provideHttpClient(withInterceptors([baseUrlInterceptor])),
        provideHttpClientTesting(),
        provideRouter([]),
      ],
    }).compileComponents();
    TestBed.inject(SessionService).start({
      token: 'jwt-test',
      username: 'director',
      expires_at: '2030-01-01T00:00:00Z',
      user_id: '00000000-0000-0000-0000-000000000001',
      employee_id: null,
      email: 'director@example.com',
      role: 'director',
    });
    fixture = TestBed.createComponent(GuardiansListComponent);
    http = TestBed.inject(HttpTestingController);
    fixture.detectChanges();
    initialRequest = http.expectOne(
      `${environment.apiBaseUrl}/guardians?page=1&page_size=25`,
    );
  }

  afterEach(() => http.verify());

  it('fetches the first page on init', async () => {
    await createComponent();
    expect(initialRequest.request.method).toBe('GET');
    initialRequest.flush(emptyPage);
  });

  it('renders one card per guardian', async () => {
    await createComponent();
    initialRequest.flush(pageOf([guardian('00000000-0000-0000-0000-000000000001', 'Madre')]));
    fixture.detectChanges();
    const cards = fixture.debugElement.queryAll(By.css('a[href*="/directory/guardians/"]'));
    expect(cards.length).toBe(1);
    expect(cards[0].nativeElement.textContent).toContain('Ana Lovelace');
  });

  it('shows the empty state when no guardians are returned', async () => {
    await createComponent();
    initialRequest.flush(emptyPage);
    fixture.detectChanges();
    const empty = fixture.debugElement.query(By.css('[data-testid="empty"]'));
    expect(empty).not.toBeNull();
  });

  describe('create guardian modal', () => {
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

    it('opens the dialog when the create button is clicked', async () => {
      await createComponent();
      initialRequest.flush(emptyPage);
      fixture.detectChanges();

      fixture.debugElement.query(By.css('[data-testid="open-create"]')).nativeElement.click();
      fixture.detectChanges();

      const dialog = fixture.debugElement.query(By.css('dialog[open]'));
      expect(dialog).not.toBeNull();
    });

    it('POSTs the combined person + guardian payload and prepends the result', async () => {
      await createComponent();
      initialRequest.flush(emptyPage);
      fixture.detectChanges();

      fixture.debugElement.query(By.css('[data-testid="open-create"]')).nativeElement.click();
      fixture.detectChanges();

      const component = fixture.componentInstance;
      component['createForm'].patchValue({
        first_names: 'Ana',
        last_names: 'Lovelace',
        occupation: 'Docente',
      });

      // Avanzar 1 step (Identidad -> Documento y contacto).
      fixture.debugElement.query(By.css('[data-testid="wizard-next"]')).nativeElement.click();
      fixture.detectChanges();

      const submitBtn = fixture.debugElement.query(By.css('[data-testid="wizard-submit"]'))
        .nativeElement;
      submitBtn.click();
      fixture.detectChanges();

      const req = http.expectOne(`${environment.apiBaseUrl}/guardians`);
      expect(req.request.method).toBe('POST');
      expect(req.request.body).toEqual({
        person: {
          first_names: 'Ana',
          last_names: 'Lovelace',
          gender: 'female',
        },
        occupation: 'Docente',
      });
      req.flush(guardian('00000000-0000-0000-0000-000000000555', 'Docente'));
      fixture.detectChanges();

      const dialog = fixture.debugElement.query(By.css('dialog[open]'));
      expect(dialog).toBeNull();
      const cards = fixture.debugElement.queryAll(By.css('a[href*="/directory/guardians/"]'));
      expect(cards[0].nativeElement.textContent).toContain('Ana Lovelace');
    });

    it('surfaces the server error message inside the dialog when the POST fails', async () => {
      await createComponent();
      initialRequest.flush(emptyPage);
      fixture.detectChanges();

      fixture.debugElement.query(By.css('[data-testid="open-create"]')).nativeElement.click();
      fixture.detectChanges();

      const component = fixture.componentInstance;
      component['createForm'].patchValue({
        first_names: 'Ana',
        last_names: 'Lovelace',
      });

      fixture.debugElement.query(By.css('[data-testid="wizard-next"]')).nativeElement.click();
      fixture.detectChanges();

      const submitBtn = fixture.debugElement.query(By.css('[data-testid="wizard-submit"]'))
        .nativeElement;
      submitBtn.click();
      fixture.detectChanges();

      const req = http.expectOne(`${environment.apiBaseUrl}/guardians`);
      req.flush(
        { error: 'validation_error', message: 'first_names is required' },
        { status: 400, statusText: 'Bad Request' },
      );
      fixture.detectChanges();

      const alert = fixture.debugElement.query(By.css('dialog [role="alert"]'));
      expect(alert?.nativeElement.textContent).toContain('first_names is required');
      const dialog = fixture.debugElement.query(By.css('dialog[open]'));
      expect(dialog).not.toBeNull();
    });

    it('blocks advancement at step 0 when required fields are empty', async () => {
      await createComponent();
      initialRequest.flush(emptyPage);
      fixture.detectChanges();

      fixture.debugElement.query(By.css('[data-testid="open-create"]')).nativeElement.click();
      fixture.detectChanges();

      fixture.debugElement.query(By.css('[data-testid="wizard-next"]')).nativeElement.click();
      fixture.detectChanges();

      const component = fixture.componentInstance;
      expect(component['currentStep']()).toBe(0);
      expect(component['createForm'].controls.first_names.touched).toBe(true);
    });

    it('Atrás is disabled on step 0', async () => {
      await createComponent();
      initialRequest.flush(emptyPage);
      fixture.detectChanges();

      fixture.debugElement.query(By.css('[data-testid="open-create"]')).nativeElement.click();
      fixture.detectChanges();

      const prev = fixture.debugElement.query(By.css('[data-testid="wizard-prev"]')).nativeElement as HTMLButtonElement;
      expect(prev.disabled).toBe(true);
    });
  });

  it('sends the search term to the server after debounce', async () => {
    await createComponent();
    initialRequest.flush(emptyPage);
    fixture.detectChanges();

    const component = fixture.componentInstance;
    component['searchControl'].setValue('Ana');
    await new Promise((resolve) => setTimeout(resolve, 350));
    fixture.detectChanges();

    const req = http.expectOne((r) => r.url === `${environment.apiBaseUrl}/guardians`);
    expect(req.request.params.get('q')).toBe('Ana');
    expect(req.request.params.get('page')).toBe('1');
    req.flush(emptyPage);
    fixture.detectChanges();
    expect(fixture.debugElement.query(By.css('[data-testid="no-matches"]'))).not.toBeNull();
  });

  it('does not render the retired Personas tab', async () => {
    await createComponent();
    initialRequest.flush(emptyPage);
    fixture.detectChanges();
    const nav = fixture.debugElement.query(By.css('nav[aria-label="Secciones del directorio"]'));
    expect(nav.nativeElement.textContent).not.toContain('Personas');
  });
});