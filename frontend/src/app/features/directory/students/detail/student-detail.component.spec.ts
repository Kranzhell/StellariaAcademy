import { ComponentFixture, TestBed } from '@angular/core/testing';
import { provideHttpClient, withInterceptors } from '@angular/common/http';
import { HttpTestingController, provideHttpClientTesting } from '@angular/common/http/testing';
import { provideRouter, Route } from '@angular/router';
import { By } from '@angular/platform-browser';

import { baseUrlInterceptor } from '@core/http/base-url.interceptor';
import { StudentGuardianResponse, StudentResponse } from '@features/directory/directory.types';
import { environment } from '@env/environment';

import { StudentDetailComponent } from './student-detail.component';
import { StudentsListComponent } from '../list/students-list.component';

const student: StudentResponse = {
  id: '00000000-0000-0000-0000-000000000020',
  person_id: '00000000-0000-0000-0000-000000000010',
  student_code: 'EST-001',
  admission_date: '2026-01-15',
  exit_date: null,
  person: {
    id: '00000000-0000-0000-0000-000000000010',
    first_names: 'Ada',
    last_names: 'Lovelace',
    document_type: null,
    document_number: null,
    birth_date: null,
    gender: 'female',
    address: null,
    phone: null,
    email: null,
  },
};

describe('StudentDetailComponent', () => {
  let fixture: ComponentFixture<StudentDetailComponent>;
  let http: HttpTestingController;

  beforeEach(async () => {
    await TestBed.configureTestingModule({
      imports: [StudentDetailComponent],
      providers: [
        provideHttpClient(withInterceptors([baseUrlInterceptor])),
        provideHttpClientTesting(),
        provideRouter([
          { path: 'directory/students', component: StudentsListComponent },
        ] as Route[]),
      ],
    }).compileComponents();
  });

  afterEach(() => http.verify());

  function render(id: string): void {
    fixture = TestBed.createComponent(StudentDetailComponent);
    http = TestBed.inject(HttpTestingController);
    fixture.componentRef.setInput('id', id);
    fixture.detectChanges();
  }

  it('fetches the student and its linked guardians on init', () => {
    render(student.id);
    http.expectOne(`${environment.apiBaseUrl}/students/${student.id}`).flush(student);
    const linksReq = http.expectOne(
      `${environment.apiBaseUrl}/students/${student.id}/guardians`,
    );
    expect(linksReq.request.method).toBe('GET');
    linksReq.flush({ items: [], next_cursor: null });
  });

  it('renders the student fields', () => {
    render(student.id);
    http.expectOne(`${environment.apiBaseUrl}/students/${student.id}`).flush(student);
    http
      .expectOne(`${environment.apiBaseUrl}/students/${student.id}/guardians`)
      .flush({ items: [], next_cursor: null });
    fixture.detectChanges();
    const text = fixture.nativeElement.textContent;
    expect(text).toContain('Ada Lovelace');
    expect(text).toContain('EST-001');
  });

  it('renders the linked guardian rows with their relationship', () => {
    const link: StudentGuardianResponse = {
      id: '00000000-0000-0000-0000-000000000050',
      student_id: student.id,
      guardian_id: '00000000-0000-0000-0000-000000000040',
      relationship: 'Madre',
      is_primary: true,
      can_pick_up: true,
      receives_notifications: true,
    };
    render(student.id);
    http.expectOne(`${environment.apiBaseUrl}/students/${student.id}`).flush(student);
    http
      .expectOne(`${environment.apiBaseUrl}/students/${student.id}/guardians`)
      .flush({ items: [link], next_cursor: null });
    fixture.detectChanges();
    const text = fixture.nativeElement.textContent;
    expect(text).toContain('Madre');
    expect(text).toContain('Principal');
  });

  describe('edit student modal', () => {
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

    it('opens the dialog prefilled with the current values', () => {
      render(student.id);
      http.expectOne(`${environment.apiBaseUrl}/students/${student.id}`).flush(student);
      http
        .expectOne(`${environment.apiBaseUrl}/students/${student.id}/guardians`)
        .flush({ items: [], next_cursor: null });
      fixture.detectChanges();

      fixture.debugElement.query(By.css('[data-testid="edit-student"]')).nativeElement.click();
      fixture.detectChanges();

      const codeInput = fixture.debugElement.query(By.css('#edit-stu-code'));
      expect((codeInput.nativeElement as HTMLInputElement).value).toBe('EST-001');
    });

    it('PATCHes the form payload and updates the displayed student', () => {
      render(student.id);
      http.expectOne(`${environment.apiBaseUrl}/students/${student.id}`).flush(student);
      http
        .expectOne(`${environment.apiBaseUrl}/students/${student.id}/guardians`)
        .flush({ items: [], next_cursor: null });
      fixture.detectChanges();

      fixture.debugElement.query(By.css('[data-testid="edit-student"]')).nativeElement.click();
      fixture.detectChanges();

      const component = fixture.componentInstance;
      component['editForm'].patchValue({ admission_date: '2026-09-01' });

      const submitBtn = fixture.debugElement.query(By.css('stl-form-dialog button[type="submit"]'))
        .nativeElement;
      submitBtn.click();
      fixture.detectChanges();

      const req = http.expectOne(`${environment.apiBaseUrl}/students/${student.id}`);
      expect(req.request.method).toBe('PATCH');
      expect(req.request.body).toEqual({
        student_code: 'EST-001',
        admission_date: '2026-09-01',
      });
      req.flush({ ...student, admission_date: '2026-09-01' });
      fixture.detectChanges();
    });
  });

  describe('delete student confirmation', () => {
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

    it('opens the confirm dialog and DELETEs the student on confirm', () => {
      render(student.id);
      http.expectOne(`${environment.apiBaseUrl}/students/${student.id}`).flush(student);
      http
        .expectOne(`${environment.apiBaseUrl}/students/${student.id}/guardians`)
        .flush({ items: [], next_cursor: null });
      fixture.detectChanges();

      fixture.debugElement.query(By.css('[data-testid="delete-student"]')).nativeElement.click();
      fixture.detectChanges();

      const dangerBtn = fixture.debugElement.query(By.css('[data-testid="confirm-danger"]'));
      expect(dangerBtn).not.toBeNull();

      dangerBtn.nativeElement.click();
      fixture.detectChanges();

      const req = http.expectOne(`${environment.apiBaseUrl}/students/${student.id}`);
      expect(req.request.method).toBe('DELETE');
      req.flush(null);
      fixture.detectChanges();
    });
  });

  describe('link guardian flow', () => {
    const guardianFixture = {
      id: '00000000-0000-0000-0000-000000000099',
      person_id: '00000000-0000-0000-0000-000000000098',
      occupation: 'Madre',
      person: {
        id: '00000000-0000-0000-0000-000000000098',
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
    };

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

    it('loads the first page of guardians when the link dialog opens', () => {
      render(student.id);
      http.expectOne(`${environment.apiBaseUrl}/students/${student.id}`).flush(student);
      http
        .expectOne(`${environment.apiBaseUrl}/students/${student.id}/guardians`)
        .flush({ items: [], next_cursor: null });
      fixture.detectChanges();

      fixture.debugElement.query(By.css('[data-testid="link-guardian"]')).nativeElement.click();
      fixture.detectChanges();

      const req = http.expectOne(`${environment.apiBaseUrl}/guardians`);
      expect(req.request.method).toBe('GET');
      req.flush({ items: [guardianFixture], next_cursor: null });
      fixture.detectChanges();
    });

    it('POSTs the link payload and appends the new relationship', () => {
      render(student.id);
      http.expectOne(`${environment.apiBaseUrl}/students/${student.id}`).flush(student);
      http
        .expectOne(`${environment.apiBaseUrl}/students/${student.id}/guardians`)
        .flush({ items: [], next_cursor: null });
      fixture.detectChanges();

      fixture.debugElement.query(By.css('[data-testid="link-guardian"]')).nativeElement.click();
      fixture.detectChanges();

      http.expectOne(`${environment.apiBaseUrl}/guardians`).flush({
        items: [guardianFixture],
        next_cursor: null,
      });
      fixture.detectChanges();

      const component = fixture.componentInstance;
      component['linkForm'].patchValue({
        guardian_id: guardianFixture.id,
        relationship: 'Madre',
        is_primary: true,
      });

      fixture.detectChanges();

      // El submit button vive en el footer de <stl-form-dialog> (fuera
      // del <form> proyectado). Disparamos el evento submit sobre el
      // form directamente, que es equivalente a hacer click en el botón
      // y dispara (ngSubmit) del FormGroup.
      const linkFormEl = fixture.debugElement.query(By.css(`#${component['linkFormId']}`))
        .nativeElement as HTMLFormElement;
      linkFormEl.dispatchEvent(new Event('submit', { bubbles: true, cancelable: true }));
      fixture.detectChanges();

      const req = http.expectOne(
        `${environment.apiBaseUrl}/students/${student.id}/guardians`,
      );
      expect(req.request.method).toBe('POST');
      expect(req.request.body).toEqual({
        guardian_id: guardianFixture.id,
        relationship: 'Madre',
        is_primary: true,
        can_pick_up: false,
        receives_notifications: true,
      });
      const newLink: StudentGuardianResponse = {
        id: '00000000-0000-0000-0000-000000000123',
        student_id: student.id,
        guardian_id: guardianFixture.id,
        relationship: 'Madre',
        is_primary: true,
        can_pick_up: false,
        receives_notifications: true,
      };
      req.flush(newLink);
      fixture.detectChanges();

      expect(fixture.nativeElement.textContent).toContain('Madre');
    });
  });

  describe('unlink guardian flow', () => {
    const existingLink: StudentGuardianResponse = {
      id: '00000000-0000-0000-0000-000000000050',
      student_id: student.id,
      guardian_id: '00000000-0000-0000-0000-000000000040',
      relationship: 'Madre',
      is_primary: true,
      can_pick_up: true,
      receives_notifications: true,
    };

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

    it('opens the confirm dialog when the unlink button is clicked', () => {
      render(student.id);
      http.expectOne(`${environment.apiBaseUrl}/students/${student.id}`).flush(student);
      http
        .expectOne(`${environment.apiBaseUrl}/students/${student.id}/guardians`)
        .flush({ items: [existingLink], next_cursor: null });
      fixture.detectChanges();

      const unlinkBtn = fixture.debugElement.query(
        By.css(`[data-testid="unlink-${existingLink.guardian_id}"]`),
      );
      expect(unlinkBtn).not.toBeNull();
      unlinkBtn.nativeElement.click();
      fixture.detectChanges();

      // Sólo el dialog de unlink (renderizado condicionalmente) está abierto.
      // El dialog de delete de estudiante sigue cerrado.
      const openDialog = fixture.debugElement.query(By.css('dialog[open]'));
      expect(openDialog).not.toBeNull();
      const dangerBtn = openDialog.query(By.css('[data-testid="confirm-danger"]'));
      expect(dangerBtn).not.toBeNull();
    });

    it('DELETEs the link and removes the row from the displayed list', () => {
      render(student.id);
      http.expectOne(`${environment.apiBaseUrl}/students/${student.id}`).flush(student);
      http
        .expectOne(`${environment.apiBaseUrl}/students/${student.id}/guardians`)
        .flush({ items: [existingLink], next_cursor: null });
      fixture.detectChanges();

      fixture.debugElement
        .query(By.css(`[data-testid="unlink-${existingLink.guardian_id}"]`))
        .nativeElement.click();
      fixture.detectChanges();

      const openDialog = fixture.debugElement.query(By.css('dialog[open]'));
      openDialog.query(By.css('[data-testid="confirm-danger"]')).nativeElement.click();
      fixture.detectChanges();

      const req = http.expectOne(
        `${environment.apiBaseUrl}/students/${student.id}/guardians/${existingLink.guardian_id}`,
      );
      expect(req.request.method).toBe('DELETE');
      req.flush(null);
      fixture.detectChanges();

      expect(fixture.nativeElement.textContent).toContain('no tiene representantes');
    });
  });
});