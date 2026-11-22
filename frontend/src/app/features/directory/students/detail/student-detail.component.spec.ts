import { ComponentFixture, TestBed } from '@angular/core/testing';
import { provideHttpClient, withInterceptors } from '@angular/common/http';
import { HttpTestingController, provideHttpClientTesting } from '@angular/common/http/testing';
import { provideRouter, Route } from '@angular/router';
import { By } from '@angular/platform-browser';

import { Role } from '@core/auth/permissions';
import { SessionService } from '@core/session/session.service';
import { baseUrlInterceptor } from '@core/http/base-url.interceptor';
import {
  Page,
  PersonSearchHit,
  StudentGuardianResponse,
  StudentResponse,
} from '@features/directory/directory.types';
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

function pageOf<T>(items: T[], page = 1): Page<T> {
  return {
    items,
    page,
    page_size: 25,
    total_pages: 1,
    total_items: items.length,
  };
}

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
          { path: 'enrollment/enrollments', component: StudentsListComponent },
          { path: 'directory/guardians/:id', component: StudentsListComponent },
        ] as Route[]),
      ],
    }).compileComponents();
  });

  afterEach(() => http.verify());

  function render(id: string, role: Role = Role.Director): void {
    TestBed.inject(SessionService).start({
      token: 'jwt-test',
      username: role,
      expires_at: '2030-01-01T00:00:00Z',
      user_id: '00000000-0000-0000-0000-000000000001',
      employee_id: null,
      email: `${role}@example.com`,
      role,
    });
    fixture = TestBed.createComponent(StudentDetailComponent);
    http = TestBed.inject(HttpTestingController);
    fixture.componentRef.setInput('id', id);
    fixture.detectChanges();
  }

  it('fetches the student and its linked guardians on init', () => {
    render(student.id);
    http.expectOne(`${environment.apiBaseUrl}/students/${student.id}`).flush(student);
    const linksReq = http.expectOne(
      `${environment.apiBaseUrl}/students/${student.id}/guardians?page=1&page_size=100`,
    );
    expect(linksReq.request.method).toBe('GET');
    linksReq.flush(pageOf([]));
  });

  it('renders the student fields', () => {
    render(student.id);
    http.expectOne(`${environment.apiBaseUrl}/students/${student.id}`).flush(student);
    http
      .expectOne(`${environment.apiBaseUrl}/students/${student.id}/guardians?page=1&page_size=100`)
      .flush(pageOf([]));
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
      relationship: 'mother',
      is_primary: true,
      can_pick_up: true,
      receives_notifications: true,
    };
    render(student.id);
    http.expectOne(`${environment.apiBaseUrl}/students/${student.id}`).flush(student);
    http
      .expectOne(`${environment.apiBaseUrl}/students/${student.id}/guardians?page=1&page_size=100`)
      .flush(pageOf([link]));
    fixture.detectChanges();
    const text = fixture.nativeElement.textContent;
    expect(text).toContain('Madre');
    expect(text).toContain('Principal');
  });

  it('el docente ve «Volver a Mi Curso» y los representantes sin enlace', () => {
    const link: StudentGuardianResponse = {
      id: '00000000-0000-0000-0000-000000000050',
      student_id: student.id,
      guardian_id: '00000000-0000-0000-0000-000000000040',
      relationship: 'mother',
      is_primary: true,
      can_pick_up: true,
      receives_notifications: true,
    };
    render(student.id, Role.Teacher);
    http.expectOne(`${environment.apiBaseUrl}/students/${student.id}`).flush(student);
    http
      .expectOne(`${environment.apiBaseUrl}/students/${student.id}/guardians?page=1&page_size=100`)
      .flush(pageOf([link]));
    fixture.detectChanges();

    const el = fixture.nativeElement as HTMLElement;
    expect(el.textContent).toContain('Volver a Mi Curso');
    expect(el.textContent).not.toContain('Volver a estudiantes');
    expect(el.querySelector('a[href="/enrollment/enrollments"]')).not.toBeNull();
    expect(el.textContent).toContain('Representante vinculado');
    expect(el.querySelector('a[href^="/directory/guardians/"]')).toBeNull();
  });

  it('dirección mantiene «Volver a estudiantes» y el enlace al representante', () => {
    const link: StudentGuardianResponse = {
      id: '00000000-0000-0000-0000-000000000050',
      student_id: student.id,
      guardian_id: '00000000-0000-0000-0000-000000000040',
      relationship: 'mother',
      is_primary: true,
      can_pick_up: true,
      receives_notifications: true,
    };
    render(student.id, Role.Director);
    http.expectOne(`${environment.apiBaseUrl}/students/${student.id}`).flush(student);
    http
      .expectOne(`${environment.apiBaseUrl}/students/${student.id}/guardians?page=1&page_size=100`)
      .flush(pageOf([link]));
    fixture.detectChanges();

    const el = fixture.nativeElement as HTMLElement;
    expect(el.textContent).toContain('Volver a estudiantes');
    expect(el.querySelector('a[href="/directory/students"]')).not.toBeNull();
    expect(el.querySelector(`a[href="/directory/guardians/${link.guardian_id}"]`)).not.toBeNull();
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
        .expectOne(`${environment.apiBaseUrl}/students/${student.id}/guardians?page=1&page_size=100`)
        .flush(pageOf([]));
      fixture.detectChanges();

      fixture.debugElement.query(By.css('[data-testid="edit-student"]')).nativeElement.click();
      fixture.detectChanges();

      // El código es dato informativo de la ficha; ya no se edita en el modal.
      expect(fixture.debugElement.query(By.css('#edit-stu-code'))).toBeNull();
      expect((fixture.nativeElement as HTMLElement).textContent).toContain('EST-001');
    });

    it('PATCHes the form payload and updates the displayed student', () => {
      render(student.id);
      http.expectOne(`${environment.apiBaseUrl}/students/${student.id}`).flush(student);
      http
        .expectOne(`${environment.apiBaseUrl}/students/${student.id}/guardians?page=1&page_size=100`)
        .flush(pageOf([]));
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
        admission_date: '2026-09-01',
        exit_date: null,
      });
      req.flush({ ...student, admission_date: '2026-09-01' });
      fixture.detectChanges();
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
      render(student.id);
      http.expectOne(`${environment.apiBaseUrl}/students/${student.id}`).flush(student);
      http
        .expectOne(`${environment.apiBaseUrl}/students/${student.id}/guardians?page=1&page_size=100`)
        .flush(pageOf([]));
      fixture.detectChanges();

      fixture.debugElement
        .query(By.css('[data-testid="edit-personal-data"]'))
        .nativeElement.click();
      fixture.detectChanges();

      const dialog = fixture.debugElement.query(By.css('stl-person-edit-dialog'));
      expect(dialog).not.toBeNull();
      const names = dialog.query(By.css('#person-edit-first-names')).nativeElement as HTMLInputElement;
      expect(names.value).toBe('Ada');
      names.value = 'Ada Maria';
      names.dispatchEvent(new Event('input'));
      fixture.detectChanges();

      dialog.query(By.css('button[type="submit"]')).nativeElement.click();
      fixture.detectChanges();
      const req = http.expectOne(`${environment.apiBaseUrl}/people/${student.person_id}`);
      expect(req.request.method).toBe('PATCH');
      expect(req.request.body.first_names).toBe('Ada Maria');
      expect(req.request.body.document_type).toBeUndefined();
      req.flush({ ...student.person, first_names: 'Ada Maria' });
      fixture.detectChanges();

      const updated = { ...student, person: { ...student.person, first_names: 'Ada Maria' } };
      http.expectOne(`${environment.apiBaseUrl}/students/${student.id}`).flush(updated);
      http
        .expectOne(`${environment.apiBaseUrl}/students/${student.id}/guardians?page=1&page_size=100`)
        .flush(pageOf([]));
      fixture.detectChanges();
      expect(fixture.nativeElement.textContent).toContain('Ada Maria');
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
        .expectOne(`${environment.apiBaseUrl}/students/${student.id}/guardians?page=1&page_size=100`)
        .flush(pageOf([]));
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
        gender: 'female' as const,
        address: null,
        phone: null,
        email: null,
      },
    };

    const personHit = (withGuardianProfile = true): PersonSearchHit => ({
      ...guardianFixture.person,
      profiles: {
        employee: null,
        student: null,
        guardian: withGuardianProfile
          ? { id: guardianFixture.id, occupation: guardianFixture.occupation }
          : null,
      },
      linked_students_count: 0,
    });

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

    it('opens the person lookup without preloading 100 guardians', () => {
      render(student.id);
      http.expectOne(`${environment.apiBaseUrl}/students/${student.id}`).flush(student);
      http
        .expectOne(`${environment.apiBaseUrl}/students/${student.id}/guardians?page=1&page_size=100`)
        .flush(pageOf([]));
      fixture.detectChanges();

      fixture.debugElement.query(By.css('[data-testid="link-guardian"]')).nativeElement.click();
      fixture.detectChanges();

      expect(fixture.debugElement.query(By.css('stl-person-lookup'))).not.toBeNull();
      expect(fixture.debugElement.query(By.css('#link-guardian-id'))).toBeNull();
      http.expectNone(`${environment.apiBaseUrl}/guardians?page_size=100`);
    });

    it('POSTs the link payload and appends the new relationship', () => {
      render(student.id);
      http.expectOne(`${environment.apiBaseUrl}/students/${student.id}`).flush(student);
      http
        .expectOne(`${environment.apiBaseUrl}/students/${student.id}/guardians?page=1&page_size=100`)
        .flush(pageOf([]));
      fixture.detectChanges();

      fixture.debugElement.query(By.css('[data-testid="link-guardian"]')).nativeElement.click();
      fixture.detectChanges();

      const component = fixture.componentInstance;
      component['onGuardianFound'](personHit());
      component['linkForm'].patchValue({
        relationship: 'mother',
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
        relationship: 'mother',
        is_primary: true,
        can_pick_up: false,
        receives_notifications: true,
      });
      const newLink: StudentGuardianResponse = {
        id: '00000000-0000-0000-0000-000000000123',
        student_id: student.id,
        guardian_id: guardianFixture.id,
        relationship: 'mother',
        is_primary: true,
        can_pick_up: false,
        receives_notifications: true,
      };
      req.flush(newLink);
      fixture.detectChanges();

      expect(fixture.nativeElement.textContent).toContain('Madre');
    });

    it('warns and blocks the link when the found person is not a guardian yet', () => {
      render(student.id);
      http.expectOne(`${environment.apiBaseUrl}/students/${student.id}`).flush(student);
      http
        .expectOne(`${environment.apiBaseUrl}/students/${student.id}/guardians?page=1&page_size=100`)
        .flush(pageOf([]));
      fixture.detectChanges();

      fixture.debugElement.query(By.css('[data-testid="link-guardian"]')).nativeElement.click();
      fixture.detectChanges();

      const component = fixture.componentInstance;
      component['onGuardianFound'](personHit(false));
      component['linkForm'].patchValue({ relationship: 'mother' });
      fixture.detectChanges();

      expect(fixture.nativeElement.textContent).toContain('aún no es representante');
      expect(component['linkForm'].controls.guardian_id.value).toBe('');

      const linkFormEl = fixture.debugElement.query(By.css(`#${component['linkFormId']}`))
        .nativeElement as HTMLFormElement;
      linkFormEl.dispatchEvent(new Event('submit', { bubbles: true, cancelable: true }));
      fixture.detectChanges();
      http.expectNone(
        (r) =>
          r.method === 'POST' && r.url === `${environment.apiBaseUrl}/students/${student.id}/guardians`,
      );
    });

    it('creates a new guardian and links it in one step', () => {
      render(student.id);
      http.expectOne(`${environment.apiBaseUrl}/students/${student.id}`).flush(student);
      http
        .expectOne(`${environment.apiBaseUrl}/students/${student.id}/guardians?page=1&page_size=100`)
        .flush(pageOf([]));
      fixture.detectChanges();

      fixture.debugElement.query(By.css('[data-testid="link-guardian"]')).nativeElement.click();
      fixture.detectChanges();

      fixture.debugElement.query(By.css('[data-testid="link-mode-new"]')).nativeElement.click();
      fixture.detectChanges();

      const component = fixture.componentInstance;
      component['createGuardianForm'].patchValue({
        first_names: 'Rosa',
        last_names: 'Nueva',
        document_type: 'V',
        document_number: '',
        relationship: 'mother',
        is_primary: true,
      });
      fixture.detectChanges();

      const formEl = fixture.debugElement.query(
        By.css(`#${component['createGuardianFormId']}`),
      ).nativeElement as HTMLFormElement;
      formEl.dispatchEvent(new Event('submit', { bubbles: true, cancelable: true }));
      fixture.detectChanges();

      // Sin documento: ambos campos viajan como undefined.
      const createReq = http.expectOne(`${environment.apiBaseUrl}/guardians`);
      expect(createReq.request.method).toBe('POST');
      expect(createReq.request.body.person.first_names).toBe('Rosa');
      expect(createReq.request.body.person.document_type).toBeUndefined();
      expect(createReq.request.body.person.document_number).toBeUndefined();
      createReq.flush(guardianFixture);

      const linkReq = http.expectOne(
        `${environment.apiBaseUrl}/students/${student.id}/guardians`,
      );
      expect(linkReq.request.body).toEqual({
        guardian_id: guardianFixture.id,
        relationship: 'mother',
        is_primary: true,
        can_pick_up: false,
        receives_notifications: true,
      });
      const newLink: StudentGuardianResponse = {
        id: '00000000-0000-0000-0000-000000000124',
        student_id: student.id,
        guardian_id: guardianFixture.id,
        relationship: 'mother',
        is_primary: true,
        can_pick_up: false,
        receives_notifications: true,
      };
      linkReq.flush(newLink);
      fixture.detectChanges();

      expect(fixture.nativeElement.textContent).toContain('Madre');
    });
  });

  describe('unlink guardian flow', () => {
    const existingLink: StudentGuardianResponse = {
      id: '00000000-0000-0000-0000-000000000050',
      student_id: student.id,
      guardian_id: '00000000-0000-0000-0000-000000000040',
      relationship: 'mother',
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
        .expectOne(`${environment.apiBaseUrl}/students/${student.id}/guardians?page=1&page_size=100`)
        .flush(pageOf([existingLink]));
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
        .expectOne(`${environment.apiBaseUrl}/students/${student.id}/guardians?page=1&page_size=100`)
        .flush(pageOf([existingLink]));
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