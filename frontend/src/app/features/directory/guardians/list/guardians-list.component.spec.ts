import { ComponentFixture, TestBed } from '@angular/core/testing';
import { provideHttpClient, withInterceptors } from '@angular/common/http';
import { HttpTestingController, provideHttpClientTesting } from '@angular/common/http/testing';
import { provideRouter } from '@angular/router';
import { By } from '@angular/platform-browser';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import { SessionService } from '@core/session/session.service';
import { baseUrlInterceptor } from '@core/http/base-url.interceptor';
import { GuardianResponse, Page, PersonSearchHit } from '@features/directory/directory.types';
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

const personHit = (withGuardianProfile: boolean): PersonSearchHit => ({
  id: 'person-1',
  first_names: 'Rosa',
  last_names: 'Nueva',
  document_type: 'V',
  document_number: '14820310',
  birth_date: null,
  gender: 'female',
  address: null,
  phone: null,
  email: null,
  profiles: {
    employee: null,
    student: null,
    guardian: withGuardianProfile ? { id: 'gua-99', occupation: 'Madre' } : null,
  },
  linked_students_count: 0,
});

function pageOf(items: GuardianResponse[], page = 1, totalPages = 1): Page<GuardianResponse> {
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
    initialRequest = http.expectOne(`${environment.apiBaseUrl}/guardians?page=1&page_size=25`);
  }

  function openDialog(): void {
    initialRequest.flush(emptyPage);
    fixture.detectChanges();
    fixture.debugElement.query(By.css('[data-testid="open-create"]')).nativeElement.click();
    fixture.detectChanges();
  }

  /** Escribe la cédula y resuelve el chequeo pasivo de `/people/search`. */
  async function passiveLookup(hit: PersonSearchHit | null): Promise<void> {
    fixture.componentInstance['createForm'].controls.document_number.setValue('14820310');
    await new Promise((resolve) => setTimeout(resolve, 400));
    fixture.detectChanges();
    http.expectOne((r) => r.url === `${environment.apiBaseUrl}/people/search`)
      .flush({ items: hit ? [hit] : [] });
    fixture.detectChanges();
  }

  function submit(): void {
    const button = fixture.debugElement.query(By.css('stl-form-dialog button[type="submit"]'))
      .nativeElement as HTMLButtonElement;
    button.click();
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
    vi.useRealTimers();
    http.verify();
  });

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
    expect(fixture.debugElement.query(By.css('[data-testid="empty"]'))).not.toBeNull();
  });

  describe('create guardian dialog', () => {
    it('muestra todos los campos de una vez, con el documento antes que los nombres', async () => {
      await createComponent();
      openDialog();
      expect(fixture.debugElement.query(By.css('dialog[open]'))).not.toBeNull();
      expect(fixture.debugElement.query(By.css('stl-person-lookup'))).toBeNull();
      for (const id of ['gua-document-type', 'gua-document-number', 'gua-first-names', 'gua-last-names', 'gua-phone', 'gua-email', 'gua-occupation']) {
        expect(fixture.debugElement.query(By.css(`#${id}`)), id).not.toBeNull();
      }
      const html = fixture.nativeElement.innerHTML as string;
      expect(html.indexOf('gua-document-number')).toBeLessThan(html.indexOf('gua-first-names'));
      expect(fixture.nativeElement.textContent).not.toContain('Documento de identidad (opcional)');
      expect(fixture.debugElement.query(By.css('[data-testid="register-new"]'))).toBeNull();
    });

    it('ofrece «Usar sus datos» si la cédula ya es persona y POSTea solo person_id', async () => {
      await createComponent();
      openDialog();
      await passiveLookup(personHit(false));

      expect(fixture.debugElement.query(By.css('[data-testid="existing-person"]')).nativeElement.textContent)
        .toContain('Rosa Nueva');
      fixture.debugElement.query(By.css('[data-testid="use-existing-person"]')).nativeElement.click();
      fixture.detectChanges();
      expect(fixture.debugElement.query(By.css('[data-testid="selected-person"]'))).not.toBeNull();
      expect(fixture.debugElement.query(By.css('#gua-first-names'))).toBeNull();

      const component = fixture.componentInstance;
      component['createForm'].controls.occupation.setValue('Abuela');
      fixture.detectChanges();
      submit();

      const req = http.expectOne(`${environment.apiBaseUrl}/guardians`);
      expect(req.request.method).toBe('POST');
      expect(req.request.body).toEqual({ person_id: 'person-1', occupation: 'Abuela' });
      const created = guardian('00000000-0000-0000-0000-000000000555', 'Abuela');
      created.person = { ...created.person, first_names: 'Rosa', last_names: 'Nueva' };
      req.flush(created);
      fixture.detectChanges();

      expect(fixture.debugElement.query(By.css('dialog[open]'))).toBeNull();
      expect(fixture.nativeElement.textContent).toContain('Rosa Nueva');
    });

    it('«Deshacer» devuelve los campos de identidad tras usar una persona', async () => {
      await createComponent();
      openDialog();
      await passiveLookup(personHit(false));
      fixture.debugElement.query(By.css('[data-testid="use-existing-person"]')).nativeElement.click();
      fixture.detectChanges();

      fixture.debugElement.query(By.css('[data-testid="undo-existing-person"]')).nativeElement.click();
      fixture.detectChanges();

      expect(fixture.componentInstance['selectedPerson']()).toBeNull();
      expect(fixture.debugElement.query(By.css('#gua-first-names'))).not.toBeNull();
      expect(fixture.debugElement.query(By.css('#gua-document-number'))).not.toBeNull();
    });

    it('bloquea el alta si la cédula ya pertenece a un representante', async () => {
      await createComponent();
      openDialog();
      await passiveLookup(personHit(true));

      const banner = fixture.debugElement.query(By.css('[data-testid="already-guardian"]'));
      expect(banner.nativeElement.textContent).toContain('Ya es representante');
      expect(fixture.debugElement.query(By.css('a[href="/directory/guardians/gua-99"]'))).not.toBeNull();

      submit();
      expect(fixture.debugElement.query(By.css('dialog[open]'))).not.toBeNull();
      expect(fixture.nativeElement.textContent).toContain('ya pertenece a un representante');
      http.expectNone(`${environment.apiBaseUrl}/guardians`);
    });

    it('registers a brand new person with required document, contact and occupation', async () => {
      await createComponent();
      openDialog();
      await passiveLookup(null);

      const component = fixture.componentInstance;
      component['createForm'].patchValue({
        first_names: 'Rosa',
        last_names: 'Nueva',
        document_type: 'V',
        document_number: '14820310',
        occupation: 'Madre',
        phone: '0424-1234567',
        email: 'rosa@example.com',
      });
      fixture.detectChanges();
      submit();

      const req = http.expectOne(`${environment.apiBaseUrl}/guardians`);
      expect(req.request.method).toBe('POST');
      expect(req.request.body.person.first_names).toBe('Rosa');
      expect(req.request.body.person.last_names).toBe('Nueva');
      expect(req.request.body.person.document_type).toBe('V');
      expect(req.request.body.person.document_number).toBe('14820310');
      expect(req.request.body.person.phone).toBe('0424-1234567');
      expect(req.request.body.person.email).toBe('rosa@example.com');
      expect(req.request.body.occupation).toBe('Madre');
      req.flush(guardian('00000000-0000-0000-0000-000000000556', 'Madre'));
      fixture.detectChanges();
      expect(fixture.debugElement.query(By.css('dialog[open]'))).toBeNull();
    });

    it('limpia el aviso pasivo y la persona elegida al cerrar y reabrir el modal', async () => {
      await createComponent();
      openDialog();
      await passiveLookup(personHit(false));
      fixture.debugElement.query(By.css('[data-testid="use-existing-person"]')).nativeElement.click();
      fixture.detectChanges();
      expect(fixture.componentInstance['selectedPerson']()).not.toBeNull();

      fixture.componentInstance['closeCreateDialog']();
      fixture.detectChanges();
      expect(fixture.componentInstance['documentMatch']()).toBeNull();
      expect(fixture.componentInstance['selectedPerson']()).toBeNull();

      fixture.componentInstance['openCreateDialog']();
      fixture.detectChanges();
      expect(fixture.componentInstance['documentMatch']()).toBeNull();
      expect(fixture.componentInstance['selectedPerson']()).toBeNull();
      expect(fixture.debugElement.query(By.css('#gua-first-names'))).not.toBeNull();
    });

    it('no envía el alta sin cédula y deja el error visible en el diálogo', async () => {
      await createComponent();
      openDialog();

      const component = fixture.componentInstance;
      component['createForm'].patchValue({ first_names: 'Rosa', last_names: 'Nueva' });
      fixture.detectChanges();
      submit();

      http.expectNone(`${environment.apiBaseUrl}/guardians`);
      expect(fixture.nativeElement.textContent).toContain('Revisa el documento y el correo');
      expect(fixture.debugElement.query(By.css('dialog[open]'))).not.toBeNull();
    });

    it('surfaces the server error inside the dialog when the POST fails', async () => {
      await createComponent();
      openDialog();
      const component = fixture.componentInstance;
      component['createForm'].patchValue({
        first_names: 'Ana',
        last_names: 'Lovelace',
        document_number: '14820310',
      });
      fixture.detectChanges();

      submit();
      const req = http.expectOne(`${environment.apiBaseUrl}/guardians`);
      req.flush(
        { error: 'validation_error', message: 'first_names is required' },
        { status: 400, statusText: 'Bad Request' },
      );
      fixture.detectChanges();

      const alert = fixture.debugElement.query(By.css('dialog [role="alert"]'));
      expect(alert?.nativeElement.textContent).toContain('first_names is required');
      expect(fixture.debugElement.query(By.css('dialog[open]'))).not.toBeNull();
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

  it('no renderiza píldoras de sección (el acordeón vive en el sidebar)', async () => {
    await createComponent();
    initialRequest.flush(emptyPage);
    fixture.detectChanges();
    expect(
      fixture.debugElement.query(By.css('nav[aria-label="Secciones del directorio"]')),
    ).toBeNull();
    expect(fixture.debugElement.query(By.css('stl-section-tabs'))).toBeNull();
  });
});
