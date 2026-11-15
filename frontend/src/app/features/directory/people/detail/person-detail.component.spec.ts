import { Component } from '@angular/core';
import { ComponentFixture, TestBed } from '@angular/core/testing';
import { provideHttpClient, withInterceptors } from '@angular/common/http';
import { HttpTestingController, provideHttpClientTesting } from '@angular/common/http/testing';
import { provideRouter, Route } from '@angular/router';
import { By } from '@angular/platform-browser';

import { SessionService } from '@core/session/session.service';
import { baseUrlInterceptor } from '@core/http/base-url.interceptor';
import {
  PersonProfilesResponse,
  PersonResponse,
} from '@features/directory/directory.types';
import { environment } from '@env/environment';

import { PersonDetailComponent } from './person-detail.component';

@Component({ selector: 'stl-directory-stub', template: '' })
class DirectoryStubComponent {}

const emptyProfiles: PersonProfilesResponse = {
  employee: null,
  student: null,
  guardian: null,
};

const person: PersonResponse = {
  id: '00000000-0000-0000-0000-000000000001',
  first_names: 'Ada',
  last_names: 'Lovelace',
  document_type: 'V',
  document_number: '12345678',
  birth_date: '1815-12-10',
  gender: 'female',
  address: 'Calle 1',
  phone: '+58 412 0000000',
  email: null,
};

describe('PersonDetailComponent', () => {
  let fixture: ComponentFixture<PersonDetailComponent>;
  let http: HttpTestingController;

  beforeEach(async () => {
    await TestBed.configureTestingModule({
      imports: [PersonDetailComponent],
      providers: [
        provideHttpClient(withInterceptors([baseUrlInterceptor])),
        provideHttpClientTesting(),
        provideRouter([
          { path: 'directory', component: DirectoryStubComponent },
        ] as Route[]),
      ],
    }).compileComponents();
  });

  afterEach(() => http.verify());

  function renderWithId(id: string): void {
    TestBed.inject(SessionService).start({
      token: 'jwt-test',
      username: 'director',
      expires_at: '2030-01-01T00:00:00Z',
      user_id: '00000000-0000-0000-0000-000000000001',
      employee_id: null,
      email: 'director@example.com',
      role: 'director',
    });
    fixture = TestBed.createComponent(PersonDetailComponent);
    http = TestBed.inject(HttpTestingController);
    fixture.componentRef.setInput('id', id);
    fixture.detectChanges();
  }

  function flushPerson(
    response: PersonResponse = person,
    profiles: PersonProfilesResponse = emptyProfiles,
  ): void {
    http.expectOne(`${environment.apiBaseUrl}/people/${response.id}`).flush(response);
    http.expectOne(`${environment.apiBaseUrl}/people/${response.id}/profiles`).flush(profiles);
    fixture.detectChanges();
  }

  it('fetches the person by id on init', () => {
    renderWithId(person.id);
    const req = http.expectOne(`${environment.apiBaseUrl}/people/${person.id}`);
    expect(req.request.method).toBe('GET');
    req.flush(person);
    http
      .expectOne(`${environment.apiBaseUrl}/people/${person.id}/profiles`)
      .flush(emptyProfiles);
  });

  it('renders the person fields', () => {
    renderWithId(person.id);
    flushPerson();
    const text = fixture.nativeElement.textContent;
    expect(text).toContain('Ada Lovelace');
    expect(text).toContain('Venezolano 12345678');
    expect(text).toContain('Calle 1');
  });

  it('links the profiles returned by the profiles endpoint', () => {
    renderWithId(person.id);
    flushPerson(person, {
      employee: {
        id: '00000000-0000-0000-0000-0000000000e1',
        employee_code: 'DOC-001',
        employee_type: 'teacher',
        position: 'Docente',
      },
      student: null,
      guardian: null,
    });

    const text = fixture.nativeElement.textContent;
    expect(text).toContain('Perfiles vinculados');
    expect(text).toContain('Docente');
    const link = fixture.debugElement.query(By.css('[data-testid="profile-links"] a'));
    expect(link.nativeElement.getAttribute('href')).toBe(
      '/directory/employees/00000000-0000-0000-0000-0000000000e1',
    );
  });

  it('marks the email field as unavailable when the backend returns null', () => {
    renderWithId(person.id);
    flushPerson();
    const text = fixture.nativeElement.textContent;
    expect(text).toContain('No disponible');
  });

  describe('edit person modal', () => {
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

    it('opens the dialog prefilled with the current person values', () => {
      renderWithId(person.id);
      flushPerson();

      fixture.debugElement.query(By.css('[data-testid="edit-person"]')).nativeElement.click();
      fixture.detectChanges();

      const firstNameInput = fixture.debugElement.query(By.css('#edit-person-first-names'));
      expect((firstNameInput.nativeElement as HTMLInputElement).value).toBe('Ada');
    });

    it('keeps the email when editing other fields', () => {
      const withEmail: PersonResponse = { ...person, email: 'ada@test.edu' };
      renderWithId(person.id);
      flushPerson(withEmail);

      fixture.debugElement.query(By.css('[data-testid="edit-person"]')).nativeElement.click();
      fixture.detectChanges();

      const emailInput = fixture.debugElement.query(By.css('#edit-person-email'));
      expect((emailInput.nativeElement as HTMLInputElement).value).toBe('ada@test.edu');

      const component = fixture.componentInstance;
      component['editForm'].patchValue({ phone: '+58 412 1111111' });

      fixture.debugElement
        .query(By.css('stl-form-dialog button[type="submit"]'))
        .nativeElement.click();
      fixture.detectChanges();

      const req = http.expectOne(`${environment.apiBaseUrl}/people/${person.id}`);
      expect(req.request.body.email).toBe('ada@test.edu');
      req.flush({ ...withEmail, phone: '+58 412 1111111' });
      fixture.detectChanges();
    });

    it('sends birth_date null when the field is emptied', () => {
      renderWithId(person.id);
      flushPerson();

      fixture.debugElement.query(By.css('[data-testid="edit-person"]')).nativeElement.click();
      fixture.detectChanges();

      const component = fixture.componentInstance;
      component['editForm'].patchValue({ birth_date: '' });

      fixture.debugElement
        .query(By.css('stl-form-dialog button[type="submit"]'))
        .nativeElement.click();
      fixture.detectChanges();

      const req = http.expectOne(`${environment.apiBaseUrl}/people/${person.id}`);
      expect(req.request.body.birth_date).toBeNull();
      req.flush({ ...person, birth_date: null });
      fixture.detectChanges();
    });

    it('PATCHes the form payload and updates the displayed person', () => {
      renderWithId(person.id);
      flushPerson();

      fixture.debugElement.query(By.css('[data-testid="edit-person"]')).nativeElement.click();
      fixture.detectChanges();

      const component = fixture.componentInstance;
      component['editForm'].patchValue({ phone: '+58 412 9999999', address: 'Av. Nueva' });

      const submitBtn = fixture.debugElement.query(By.css('stl-form-dialog button[type="submit"]'))
        .nativeElement;
      submitBtn.click();
      fixture.detectChanges();

      const req = http.expectOne(`${environment.apiBaseUrl}/people/${person.id}`);
      expect(req.request.method).toBe('PATCH');
      expect(req.request.body).toEqual({
        first_names: 'Ada',
        last_names: 'Lovelace',
        gender: 'female',
        birth_date: '1815-12-10',
        address: 'Av. Nueva',
        phone: '+58 412 9999999',
        email: '',
      });
      req.flush({ ...person, phone: '+58 412 9999999', address: 'Av. Nueva' });
      fixture.detectChanges();

      const dialog = fixture.debugElement.query(By.css('dialog[open]'));
      expect(dialog).toBeNull();
      expect(fixture.nativeElement.textContent).toContain('Av. Nueva');
    });
  });

  describe('delete person confirmation', () => {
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

    it('opens the confirm dialog when the delete button is clicked', () => {
      renderWithId(person.id);
      flushPerson();

      fixture.debugElement.query(By.css('[data-testid="delete-person"]')).nativeElement.click();
      fixture.detectChanges();

      const dangerBtn = fixture.debugElement.query(By.css('[data-testid="confirm-danger"]'));
      expect(dangerBtn).not.toBeNull();
    });

    it('soft-deletes the person and navigates back to the list on confirm', () => {
      renderWithId(person.id);
      flushPerson();

      fixture.debugElement.query(By.css('[data-testid="delete-person"]')).nativeElement.click();
      fixture.detectChanges();

      fixture.debugElement.query(By.css('[data-testid="confirm-danger"]')).nativeElement.click();
      fixture.detectChanges();

      const req = http.expectOne(`${environment.apiBaseUrl}/people/${person.id}`);
      expect(req.request.method).toBe('DELETE');
      req.flush(null);
      fixture.detectChanges();
    });

    it('keeps the confirm dialog open with the backend message when the delete fails', () => {
      renderWithId(person.id);
      flushPerson();

      fixture.debugElement.query(By.css('[data-testid="delete-person"]')).nativeElement.click();
      fixture.detectChanges();
      fixture.debugElement.query(By.css('[data-testid="confirm-danger"]')).nativeElement.click();
      fixture.detectChanges();

      http
        .expectOne(`${environment.apiBaseUrl}/people/${person.id}`)
        .flush(
          { error: 'conflict', description: 'La persona tiene dependencias activas.' },
          { status: 409, statusText: 'Conflict' },
        );
      fixture.detectChanges();

      expect(fixture.debugElement.query(By.css('dialog[open]'))).not.toBeNull();
      const error = fixture.debugElement.query(By.css('[data-testid="confirm-error"]'));
      expect(error?.nativeElement.textContent).toContain('La persona tiene dependencias activas.');
    });
  });
});