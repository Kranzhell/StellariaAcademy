import { ComponentFixture, TestBed } from '@angular/core/testing';
import { provideHttpClient, withInterceptors } from '@angular/common/http';
import { HttpTestingController, provideHttpClientTesting } from '@angular/common/http/testing';
import { provideRouter } from '@angular/router';
import { By } from '@angular/platform-browser';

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

const emptyPage: Page<PersonResponse> = { items: [], next_cursor: null };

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
    fixture = TestBed.createComponent(PeopleListComponent);
    http = TestBed.inject(HttpTestingController);
    fixture.detectChanges();
    initialRequest = http.expectOne(`${environment.apiBaseUrl}/people`);
  }

  afterEach(() => http.verify());

  it('fetches the first page on init without query params', async () => {
    await createComponent();
    expect(initialRequest.request.method).toBe('GET');
    expect(initialRequest.request.params.has('cursor')).toBe(false);
    expect(initialRequest.request.params.has('limit')).toBe(false);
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
    initialRequest.flush({
      items: [person('00000000-0000-0000-0000-000000000001', 'Lovelace')],
      next_cursor: null,
    });
    fixture.detectChanges();
    const cards = fixture.debugElement.queryAll(By.css('a[href*="/directory/people/"]'));
    expect(cards.length).toBe(1);
    expect(cards[0].nativeElement.textContent).toContain('Lovelace');
  });

  it('hides the empty state when people are returned', async () => {
    await createComponent();
    initialRequest.flush({
      items: [person('00000000-0000-0000-0000-000000000099', 'Curie')],
      next_cursor: null,
    });
    fixture.detectChanges();
    const empty = fixture.debugElement.query(By.css('[data-testid="empty"]'));
    expect(empty).toBeNull();
  });

  it('shows a Load more button when next_cursor is non-null', async () => {
    await createComponent();
    initialRequest.flush({
      items: [person('00000000-0000-0000-0000-000000000001', 'Lovelace')],
      next_cursor: 'opaque-token',
    });
    fixture.detectChanges();
    const btn = fixture.debugElement.query(By.css('[data-testid="load-more"]'));
    expect(btn).not.toBeNull();
  });

  it('hides the Load more button when next_cursor is null', async () => {
    await createComponent();
    initialRequest.flush({
      items: [person('00000000-0000-0000-0000-000000000001', 'Lovelace')],
      next_cursor: null,
    });
    fixture.detectChanges();
    const btn = fixture.debugElement.query(By.css('[data-testid="load-more"]'));
    expect(btn).toBeNull();
  });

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

      const submitBtn = fixture.debugElement.query(By.css('stl-form-dialog button[type="submit"]'))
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

      const submitBtn = fixture.debugElement.query(By.css('stl-form-dialog button[type="submit"]'))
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
});