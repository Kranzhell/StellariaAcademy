import { ComponentFixture, TestBed } from '@angular/core/testing';
import { provideHttpClient, withInterceptors } from '@angular/common/http';
import { HttpTestingController, provideHttpClientTesting } from '@angular/common/http/testing';
import { provideRouter, Route } from '@angular/router';
import { By } from '@angular/platform-browser';

import { SessionService } from '@core/session/session.service';
import { baseUrlInterceptor } from '@core/http/base-url.interceptor';
import { GuardianResponse } from '@features/directory/directory.types';
import { environment } from '@env/environment';

import { GuardianDetailComponent } from './guardian-detail.component';
import { GuardiansListComponent } from '../list/guardians-list.component';

const guardian: GuardianResponse = {
  id: '00000000-0000-0000-0000-000000000040',
  person_id: '00000000-0000-0000-0000-000000000010',
  occupation: 'Ingeniera',
  person: {
    id: '00000000-0000-0000-0000-000000000010',
    first_names: 'Ana',
    last_names: 'Lovelace',
    document_type: 'V',
    document_number: '12345678',
    birth_date: null,
    gender: 'female',
    address: null,
    phone: null,
    email: null,
  },
};

describe('GuardianDetailComponent', () => {
  let fixture: ComponentFixture<GuardianDetailComponent>;
  let http: HttpTestingController;

  beforeEach(async () => {
    await TestBed.configureTestingModule({
      imports: [GuardianDetailComponent],
      providers: [
        provideHttpClient(withInterceptors([baseUrlInterceptor])),
        provideHttpClientTesting(),
        provideRouter([
          { path: 'directory/guardians', component: GuardiansListComponent },
        ] as Route[]),
      ],
    }).compileComponents();
  });

  afterEach(() => http.verify());

  function render(id: string): void {
    TestBed.inject(SessionService).start({
      token: 'jwt-test',
      username: 'director',
      expires_at: '2030-01-01T00:00:00Z',
      user_id: '00000000-0000-0000-0000-000000000001',
      employee_id: null,
      email: 'director@example.com',
      role: 'director',
    });
    fixture = TestBed.createComponent(GuardianDetailComponent);
    http = TestBed.inject(HttpTestingController);
    fixture.componentRef.setInput('id', id);
    fixture.detectChanges();
  }

  it('fetches the guardian by id on init', () => {
    render(guardian.id);
    const req = http.expectOne(`${environment.apiBaseUrl}/guardians/${guardian.id}`);
    expect(req.request.method).toBe('GET');
    req.flush(guardian);
  });

  it('shows the linked person document, birth date and address', () => {
    const complete: GuardianResponse = {
      ...guardian,
      person: {
        ...guardian.person,
        document_type: 'V',
        document_number: '12345678',
        birth_date: '1980-02-03',
        address: 'Av. Siempre Viva 742',
      },
    };
    render(complete.id);
    http.expectOne(`${environment.apiBaseUrl}/guardians/${complete.id}`).flush(complete);
    fixture.detectChanges();
    const text = fixture.nativeElement.textContent;
    expect(text).toContain('Venezolano 12345678');
    expect(text).toContain('1980');
    expect(text).toContain('Av. Siempre Viva 742');
  });

  it('renders the guardian fields including the occupation', () => {
    render(guardian.id);
    http.expectOne(`${environment.apiBaseUrl}/guardians/${guardian.id}`).flush(guardian);
    fixture.detectChanges();
    const text = fixture.nativeElement.textContent;
    expect(text).toContain('Ana Lovelace');
    expect(text).toContain('Ingeniera');
  });

  describe('edit guardian modal', () => {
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

    it('opens the dialog prefilled with the current occupation', () => {
      render(guardian.id);
      http.expectOne(`${environment.apiBaseUrl}/guardians/${guardian.id}`).flush(guardian);
      fixture.detectChanges();

      fixture.debugElement.query(By.css('[data-testid="edit-guardian"]')).nativeElement.click();
      fixture.detectChanges();

      const occupationInput = fixture.debugElement.query(By.css('#edit-gua-occupation'));
      expect((occupationInput.nativeElement as HTMLInputElement).value).toBe('Ingeniera');
    });

    it('PATCHes the form payload and updates the displayed guardian', () => {
      render(guardian.id);
      http.expectOne(`${environment.apiBaseUrl}/guardians/${guardian.id}`).flush(guardian);
      fixture.detectChanges();

      fixture.debugElement.query(By.css('[data-testid="edit-guardian"]')).nativeElement.click();
      fixture.detectChanges();

      const component = fixture.componentInstance;
      component['editForm'].patchValue({ occupation: 'Docente jubilada' });

      const submitBtn = fixture.debugElement.query(By.css('stl-form-dialog button[type="submit"]'))
        .nativeElement;
      submitBtn.click();
      fixture.detectChanges();

      const req = http.expectOne(`${environment.apiBaseUrl}/guardians/${guardian.id}`);
      expect(req.request.method).toBe('PATCH');
      expect(req.request.body).toEqual({ occupation: 'Docente jubilada' });
      req.flush({ ...guardian, occupation: 'Docente jubilada' });
      fixture.detectChanges();

      expect(fixture.nativeElement.textContent).toContain('Docente jubilada');
    });
  });

  describe('editar datos personales', () => {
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

    it('abre el diálogo reutilizable y recarga la ficha tras guardar', () => {
      render(guardian.id);
      http.expectOne(`${environment.apiBaseUrl}/guardians/${guardian.id}`).flush(guardian);
      fixture.detectChanges();

      fixture.debugElement
        .query(By.css('[data-testid="edit-personal-data"]'))
        .nativeElement.click();
      fixture.detectChanges();

      const dialog = fixture.debugElement.query(By.css('stl-person-edit-dialog'));
      expect(dialog).not.toBeNull();
      expect(dialog.componentInstance.documentRequired()).toBe(true);
      const address = dialog.query(By.css('#person-edit-address')).nativeElement as HTMLInputElement;
      expect(address.value).toBe('');
      address.value = 'Avenida Bolívar';
      address.dispatchEvent(new Event('input'));
      fixture.detectChanges();

      dialog.query(By.css('button[type="submit"]')).nativeElement.click();
      fixture.detectChanges();
      const req = http.expectOne(`${environment.apiBaseUrl}/people/${guardian.person_id}`);
      expect(req.request.method).toBe('PATCH');
      expect(req.request.body.address).toBe('Avenida Bolívar');
      req.flush({ ...guardian.person, address: 'Avenida Bolívar' });
      fixture.detectChanges();

      http
        .expectOne(`${environment.apiBaseUrl}/guardians/${guardian.id}`)
        .flush({ ...guardian, person: { ...guardian.person, address: 'Avenida Bolívar' } });
      fixture.detectChanges();
      expect(fixture.nativeElement.textContent).toContain('Avenida Bolívar');
    });
  });

  describe('delete guardian confirmation', () => {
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

    it('opens the confirm dialog and DELETEs the guardian on confirm', () => {
      render(guardian.id);
      http.expectOne(`${environment.apiBaseUrl}/guardians/${guardian.id}`).flush(guardian);
      fixture.detectChanges();

      fixture.debugElement.query(By.css('[data-testid="delete-guardian"]')).nativeElement.click();
      fixture.detectChanges();

      const dangerBtn = fixture.debugElement.query(By.css('[data-testid="confirm-danger"]'));
      expect(dangerBtn).not.toBeNull();

      dangerBtn.nativeElement.click();
      fixture.detectChanges();

      const req = http.expectOne(`${environment.apiBaseUrl}/guardians/${guardian.id}`);
      expect(req.request.method).toBe('DELETE');
      req.flush(null);
      fixture.detectChanges();
    });
  });
});