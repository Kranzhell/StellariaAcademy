import { ComponentFixture, TestBed } from '@angular/core/testing';
import { provideHttpClient, withInterceptors } from '@angular/common/http';
import { HttpTestingController, provideHttpClientTesting } from '@angular/common/http/testing';
import { provideRouter } from '@angular/router';
import { By } from '@angular/platform-browser';

import { SessionService } from '@core/session/session.service';
import { baseUrlInterceptor } from '@core/http/base-url.interceptor';
import { DirectoryService } from '@features/directory/directory.service';
import { Page, PersonResponse } from '@features/directory/directory.types';
import { environment } from '@env/environment';

import { PeopleListComponent } from './people-list.component';

const person = (id: string, last: string): PersonResponse => ({
  id,
  first_names: 'Ada',
  last_names: last,
  document_type: 'V',
  document_number: id.slice(0, 8),
  birth_date: null,
  gender: 'female',
  address: null,
  phone: null,
  email: null,
});

function pageOf(
  items: PersonResponse[],
  page = 1,
  totalPages = 1,
): Page<PersonResponse> {
  return {
    items,
    page,
    page_size: 25,
    total_pages: totalPages,
    total_items: items.length,
  };
}

const emptyPage = pageOf([]);

describe('PeopleListComponent', () => {
  let fixture: ComponentFixture<PeopleListComponent>;
  let http: HttpTestingController;
  let initialRequest: import('@angular/common/http/testing').TestRequest;

  async function createComponent(): Promise<void> {
    await TestBed.configureTestingModule({
      imports: [PeopleListComponent],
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
    fixture = TestBed.createComponent(PeopleListComponent);
    http = TestBed.inject(HttpTestingController);
    fixture.detectChanges();
    initialRequest = http.expectOne(
      `${environment.apiBaseUrl}/people?page=1&page_size=25`,
    );
  }

  afterEach(() => http.verify());

  it('fetches the first page on init with page/page_size', async () => {
    await createComponent();
    expect(initialRequest.request.method).toBe('GET');
    expect(initialRequest.request.params.get('page')).toBe('1');
    expect(initialRequest.request.params.get('page_size')).toBe('25');
    initialRequest.flush(emptyPage);
  });

  it('shows an empty state when no people are returned', async () => {
    await createComponent();
    initialRequest.flush(emptyPage);
    fixture.detectChanges();
    const empty = fixture.debugElement.query(By.css('[data-testid="empty"]'));
    expect(empty).not.toBeNull();
  });

  it('renders one card per person with link to the detail', async () => {
    await createComponent();
    initialRequest.flush(pageOf([person('00000000-0000-0000-0000-000000000001', 'Lovelace')]));
    fixture.detectChanges();
    const cards = fixture.debugElement.queryAll(By.css('a[href*="/directory/people/"]'));
    expect(cards.length).toBe(1);
    expect(cards[0].nativeElement.textContent).toContain('Lovelace');
  });

  it('hides the empty state when people are returned', async () => {
    await createComponent();
    initialRequest.flush(pageOf([person('00000000-0000-0000-0000-000000000099', 'Curie')]));
    fixture.detectChanges();
    const empty = fixture.debugElement.query(By.css('[data-testid="empty"]'));
    expect(empty).toBeNull();
  });

  it('shows a Load more button when total_pages is greater than page', async () => {
    await createComponent();
    initialRequest.flush(
      pageOf([person('00000000-0000-0000-0000-000000000001', 'Lovelace')], 1, 2),
    );
    fixture.detectChanges();
    const btn = fixture.debugElement.query(By.css('[data-testid="load-more"]'));
    expect(btn).not.toBeNull();
  });

  it('hides the Load more button on the last page', async () => {
    await createComponent();
    initialRequest.flush(
      pageOf([person('00000000-0000-0000-0000-000000000001', 'Lovelace')]),
    );
    fixture.detectChanges();
    const btn = fixture.debugElement.query(By.css('[data-testid="load-more"]'));
    expect(btn).toBeNull();
  });

  it('clears both the filter signal and the visible search input', async () => {
    await createComponent();
    initialRequest.flush(emptyPage);
    fixture.detectChanges();

    const input = fixture.debugElement.query(By.css('#people-search'))
      .nativeElement as HTMLInputElement;
    input.value = 'zzz';
    input.dispatchEvent(new Event('input'));
    fixture.detectChanges();
    expect(componentTerm()).toBe('zzz');

    fixture.componentInstance['clearSearch']();
    fixture.detectChanges();

    expect(componentTerm()).toBe('');
    expect(input.value).toBe('');
  });

  it('shows a retryable error state instead of an empty list when the GET fails', async () => {
    await createComponent();
    initialRequest.flush(
      { error: 'internal_error', description: 'Fallo del servidor' },
      { status: 500, statusText: 'Server Error' },
    );
    fixture.detectChanges();

    const error = fixture.debugElement.query(By.css('[data-testid="load-error"]'));
    expect(error).not.toBeNull();
    expect(error.nativeElement.textContent).toContain('Fallo del servidor');
    expect(fixture.debugElement.query(By.css('[data-testid="empty"]'))).toBeNull();

    fixture.debugElement.query(By.css('[data-testid="load-error"] button')).nativeElement.click();
    const retry = http.expectOne(`${environment.apiBaseUrl}/people?page=1&page_size=25`);
    retry.flush(emptyPage);
    fixture.detectChanges();

    expect(fixture.debugElement.query(By.css('[data-testid="load-error"]'))).toBeNull();
    expect(fixture.debugElement.query(By.css('[data-testid="empty"]'))).not.toBeNull();
  });

  function componentTerm(): string {
    return fixture.componentInstance['searchTerm']();
  }

  describe('create person modal', () => {
    beforeEach(() => {
      // JSDOM no implementa showModal/close en HTMLDialogElement.prototype.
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

    it('POSTs the form payload and prepends the created person to the list', async () => {
      await createComponent();
      initialRequest.flush(emptyPage);
      fixture.detectChanges();

      fixture.debugElement.query(By.css('[data-testid="open-create"]')).nativeElement.click();
      fixture.detectChanges();

      const component = fixture.componentInstance;
      component['createForm'].patchValue({
        first_names: 'Ada',
        last_names: 'Lovelace',
        document_type: 'V',
        document_number: '12345678',
        gender: 'female',
        birth_date: '',
        address: '',
        phone: '',
        email: '',
      });

      // Avanzar por los steps del wizard (Identidad -> Documento -> Contacto).
      fixture.debugElement.query(By.css('[data-testid="wizard-next"]')).nativeElement.click();
      fixture.detectChanges();
      fixture.debugElement.query(By.css('[data-testid="wizard-next"]')).nativeElement.click();
      fixture.detectChanges();

      const submitBtn = fixture.debugElement.query(By.css('[data-testid="wizard-submit"]'))
        .nativeElement;
      submitBtn.click();
      fixture.detectChanges();

      const req = http.expectOne(`${environment.apiBaseUrl}/people`);
      expect(req.request.method).toBe('POST');
      expect(req.request.body).toEqual({
        first_names: 'Ada',
        last_names: 'Lovelace',
        document_type: 'V',
        document_number: '12345678',
        gender: 'female',
      });
      req.flush(person('00000000-0000-0000-0000-000000000777', 'Lovelace'));
      fixture.detectChanges();

      const dialog = fixture.debugElement.query(By.css('dialog[open]'));
      expect(dialog).toBeNull();
      const cards = fixture.debugElement.queryAll(By.css('a[href*="/directory/people/"]'));
      expect(cards[0].nativeElement.textContent).toContain('Lovelace');
    });

    it('omits document_type when the number is empty (alta sin cédula)', async () => {
      await createComponent();
      initialRequest.flush(emptyPage);
      fixture.detectChanges();

      fixture.debugElement.query(By.css('[data-testid="open-create"]')).nativeElement.click();
      fixture.detectChanges();

      const component = fixture.componentInstance;
      component['createForm'].patchValue({
        first_names: 'Niña',
        last_names: 'Sin Cédula',
        document_type: 'V',
        document_number: '   ',
        gender: 'female',
      });

      fixture.debugElement.query(By.css('[data-testid="wizard-next"]')).nativeElement.click();
      fixture.detectChanges();
      fixture.debugElement.query(By.css('[data-testid="wizard-next"]')).nativeElement.click();
      fixture.detectChanges();

      fixture.debugElement.query(By.css('[data-testid="wizard-submit"]')).nativeElement.click();
      fixture.detectChanges();

      const req = http.expectOne(`${environment.apiBaseUrl}/people`);
      expect(req.request.body.document_type).toBeUndefined();
      expect(req.request.body.document_number).toBeUndefined();

      req.flush(person('00000000-0000-0000-0000-000000000778', 'Sin Cédula'));
    });

    it('shows the errorMessage inside the dialog when the POST fails', async () => {
      await createComponent();
      initialRequest.flush(emptyPage);
      fixture.detectChanges();

      fixture.debugElement.query(By.css('[data-testid="open-create"]')).nativeElement.click();
      fixture.detectChanges();

      const component = fixture.componentInstance;
      component['createForm'].patchValue({
        first_names: 'Ada',
        last_names: 'Lovelace',
      });

      // Avanzar todos los steps para llegar al boton Crear.
      fixture.debugElement.query(By.css('[data-testid="wizard-next"]')).nativeElement.click();
      fixture.detectChanges();
      fixture.debugElement.query(By.css('[data-testid="wizard-next"]')).nativeElement.click();
      fixture.detectChanges();

      const submitBtn = fixture.debugElement.query(By.css('[data-testid="wizard-submit"]'))
        .nativeElement;
      submitBtn.click();
      fixture.detectChanges();

      const req = http.expectOne(`${environment.apiBaseUrl}/people`);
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
  });

  describe('wizard navigation', () => {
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

    async function openDialog(): Promise<void> {
      await createComponent();
      initialRequest.flush(emptyPage);
      fixture.detectChanges();
      fixture.debugElement.query(By.css('[data-testid="open-create"]')).nativeElement.click();
      fixture.detectChanges();
    }

    it('starts at step 0 with stepper visible', async () => {
      await openDialog();
      const component = fixture.componentInstance;
      expect(component['currentStep']()).toBe(0);
      const stepper = fixture.debugElement.query(By.css('stl-wizard-steps'));
      expect(stepper).not.toBeNull();
    });

    it('does not advance when Siguiente is pressed with empty required fields', async () => {
      await openDialog();
      fixture.debugElement.query(By.css('[data-testid="wizard-next"]')).nativeElement.click();
      fixture.detectChanges();
      const component = fixture.componentInstance;
      expect(component['currentStep']()).toBe(0);
      expect(component['createForm'].controls.first_names.touched).toBe(true);
      expect(component['createForm'].controls.last_names.touched).toBe(true);
    });

    it('advances to step 1 when Siguiente is pressed with valid required fields', async () => {
      await openDialog();
      const component = fixture.componentInstance;
      component['createForm'].patchValue({ first_names: 'Ada', last_names: 'Lovelace' });
      fixture.debugElement.query(By.css('[data-testid="wizard-next"]')).nativeElement.click();
      fixture.detectChanges();
      expect(component['currentStep']()).toBe(1);
    });

    it('advances through all steps and shows Crear persona on the last step', async () => {
      await openDialog();
      const component = fixture.componentInstance;
      component['createForm'].patchValue({ first_names: 'Ada', last_names: 'Lovelace' });
      fixture.debugElement.query(By.css('[data-testid="wizard-next"]')).nativeElement.click();
      fixture.detectChanges();
      fixture.debugElement.query(By.css('[data-testid="wizard-next"]')).nativeElement.click();
      fixture.detectChanges();
      expect(component['currentStep']()).toBe(2);
      const submitBtn = fixture.debugElement.query(By.css('[data-testid="wizard-submit"]'));
      expect(submitBtn).not.toBeNull();
      const nextBtn = fixture.debugElement.query(By.css('[data-testid="wizard-next"]'));
      expect(nextBtn).toBeNull();
    });

    it('disables Atrás on step 0', async () => {
      await openDialog();
      const prev = fixture.debugElement.query(By.css('[data-testid="wizard-prev"]')).nativeElement as HTMLButtonElement;
      expect(prev.disabled).toBe(true);
    });

    it('Atrás decrements the current step', async () => {
      await openDialog();
      const component = fixture.componentInstance;
      component['createForm'].patchValue({ first_names: 'Ada', last_names: 'Lovelace' });
      fixture.debugElement.query(By.css('[data-testid="wizard-next"]')).nativeElement.click();
      fixture.detectChanges();
      expect(component['currentStep']()).toBe(1);
      fixture.debugElement.query(By.css('[data-testid="wizard-prev"]')).nativeElement.click();
      fixture.detectChanges();
      expect(component['currentStep']()).toBe(0);
    });

    it('resets to step 0 when the dialog is reopened', async () => {
      await openDialog();
      const component = fixture.componentInstance;
      component['createForm'].patchValue({ first_names: 'Ada', last_names: 'Lovelace' });
      fixture.debugElement.query(By.css('[data-testid="wizard-next"]')).nativeElement.click();
      fixture.detectChanges();
      expect(component['currentStep']()).toBe(1);
      // Close and reopen.
      component['closeCreateDialog']();
      fixture.detectChanges();
      component['openCreateDialog']();
      fixture.detectChanges();
      expect(component['currentStep']()).toBe(0);
    });
  });
});