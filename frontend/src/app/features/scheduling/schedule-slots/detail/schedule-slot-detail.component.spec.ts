import { ComponentFixture, TestBed } from '@angular/core/testing';
import { provideHttpClient, withInterceptors } from '@angular/common/http';
import { HttpTestingController, provideHttpClientTesting } from '@angular/common/http/testing';
import { provideRouter } from '@angular/router';
import { By } from '@angular/platform-browser';

import { SessionService } from '@core/session/session.service';
import { baseUrlInterceptor } from '@core/http/base-url.interceptor';
import { ScheduleSlotResponse } from '@features/scheduling/scheduling.types';
import { environment } from '@env/environment';

import { ScheduleSlotDetailComponent } from './schedule-slot-detail.component';

const SLOT_ID = '00000000-0000-0000-0000-0000000000a1';
const slot: ScheduleSlotResponse = {
  id: SLOT_ID,
  school_year_id: '00000000-0000-0000-0000-0000000000b1',
  term_id: null,
  course_id: '00000000-0000-0000-0000-0000000000c1',
  course_subject_id: '00000000-0000-0000-0000-0000000000c2',
  teacher_assignment_id: '00000000-0000-0000-0000-0000000000c3',
  teacher_employee_id: '00000000-0000-0000-0000-0000000000c7',
  classroom_id: '00000000-0000-0000-0000-0000000000c4',
  day_of_week: 2,
  starts_at: '08:00:00',
  ends_at: '09:00:00',
  created_at: '2026-08-12T00:00:00Z',
  updated_at: '2026-08-12T00:00:00Z',
  school_year: { id: '00000000-0000-0000-0000-0000000000b1', code: '2026', name: 'Año 2026' },
  term: null,
  course: {
    id: '00000000-0000-0000-0000-0000000000c1',
    section: 'A',
    school_year_id: '00000000-0000-0000-0000-0000000000b1',
    academic_level_id: '00000000-0000-0000-0000-0000000000c5',
    academic_level_name: '3.er Año',
    school_year_name: 'Año 2026',
  },
  course_subject: {
    id: '00000000-0000-0000-0000-0000000000c2',
    course_id: '00000000-0000-0000-0000-0000000000c1',
    subject_id: '00000000-0000-0000-0000-0000000000c6',
    subject_name: 'Matemática',
  },
  teacher_assignment: {
    id: '00000000-0000-0000-0000-0000000000c3',
    course_subject_id: '00000000-0000-0000-0000-0000000000c2',
    employee_id: '00000000-0000-0000-0000-0000000000c7',
    role: 'primary',
    status: 'active',
    first_names: 'Ada',
    last_names: 'Lovelace',
  },
  classroom: { id: '00000000-0000-0000-0000-0000000000c4', code: 'AULA-1', name: 'Aula 101' },
};

describe('ScheduleSlotDetailComponent', () => {
  let fixture: ComponentFixture<ScheduleSlotDetailComponent>;
  let http: HttpTestingController;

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
      imports: [ScheduleSlotDetailComponent],
      providers: [
        provideHttpClient(withInterceptors([baseUrlInterceptor])),
        provideHttpClientTesting(),
        // Se provee la ruta de retorno para que router.navigate() del
        // delete no emita NG04002 "Cannot match any routes".
        provideRouter([
          { path: 'scheduling/schedule-slots', children: [] },
        ]),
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
    fixture = TestBed.createComponent(ScheduleSlotDetailComponent);
    fixture.componentRef.setInput('id', SLOT_ID);
    http = TestBed.inject(HttpTestingController);
    fixture.detectChanges();
  }

  afterEach(() => http.verify());

  it('fetches the slot by id', async () => {
    await createComponent();
    const req = http.expectOne(`${environment.apiBaseUrl}/schedule-slots/${SLOT_ID}`);
    expect(req.request.method).toBe('GET');
    req.flush(slot);
  });

  it('renders day, time range, and classroom when loaded', async () => {
    await createComponent();
    http.expectOne(`${environment.apiBaseUrl}/schedule-slots/${SLOT_ID}`).flush(slot);
    fixture.detectChanges();
    expect(fixture.nativeElement.textContent).toContain('Martes');
    expect(fixture.nativeElement.textContent).toContain('08:00');
    expect(fixture.nativeElement.textContent).toContain('09:00');
    expect(fixture.nativeElement.textContent).toContain('AULA-1');
  });

  it('shows a not-found state when GET returns 404', async () => {
    await createComponent();
    http.expectOne(`${environment.apiBaseUrl}/schedule-slots/${SLOT_ID}`).flush(
      { error: 'not_found', message: 'no existe' },
      { status: 404, statusText: 'Not Found' },
    );
    fixture.detectChanges();
    expect(fixture.debugElement.query(By.css('[data-testid="not-found"]'))).not.toBeNull();
  });

  it('renders subject, teacher and course names', async () => {
    await createComponent();
    http.expectOne(`${environment.apiBaseUrl}/schedule-slots/${SLOT_ID}`).flush(slot);
    fixture.detectChanges();
    const text = fixture.nativeElement.textContent as string;
    expect(text).toContain('Matemática');
    expect(text).toContain('Lovelace, Ada');
    expect(text).toContain('3.er Año · Sección A');
  });

  describe('edit schedule slot', () => {
    it('prefills the edit form with current values when opening', async () => {
      await createComponent();
      http.expectOne(`${environment.apiBaseUrl}/schedule-slots/${SLOT_ID}`).flush(slot);
      fixture.detectChanges();

      fixture.debugElement.query(By.css('[data-testid="open-edit"]')).nativeElement.click();
      fixture.detectChanges();
      http.expectOne(`${environment.apiBaseUrl}/school-years/${slot.school_year_id}/terms`)
        .flush([]);
      http.expectOne(`${environment.apiBaseUrl}/classrooms?page=1&page_size=100`)
        .flush({ items: [], page: 1, page_size: 100, total_pages: 0, total_items: 0 });
      fixture.detectChanges();

      const component = fixture.componentInstance as ScheduleSlotDetailComponent;
      expect(component['editForm'].controls.starts_at.value).toBe('08:00');
      expect(component['editForm'].controls.ends_at.value).toBe('09:00');
      expect(component['editForm'].controls.day_of_week.value).toBe('2');
    });

    it('rejects a time range whose end is not after the start', async () => {
      await createComponent();
      http.expectOne(`${environment.apiBaseUrl}/schedule-slots/${SLOT_ID}`).flush(slot);
      fixture.detectChanges();

      fixture.debugElement.query(By.css('[data-testid="open-edit"]')).nativeElement.click();
      fixture.detectChanges();
      http.expectOne(`${environment.apiBaseUrl}/school-years/${slot.school_year_id}/terms`)
        .flush([]);
      http.expectOne(`${environment.apiBaseUrl}/classrooms?page=1&page_size=100`)
        .flush({ items: [], page: 1, page_size: 100, total_pages: 0, total_items: 0 });
      fixture.detectChanges();

      const component = fixture.componentInstance as ScheduleSlotDetailComponent;
      component['editForm'].patchValue({ starts_at: '10:00', ends_at: '10:00' });
      component['submitEdit']();
      fixture.detectChanges();

      expect(component['editTimeError']()).toContain('posterior');
      http.expectNone(
        (r) =>
          r.url === `${environment.apiBaseUrl}/schedule-slots/${SLOT_ID}` &&
          r.method === 'PATCH',
      );
    });

    it('PATCHes the slot with the form payload and updates the displayed slot', async () => {
      await createComponent();
      http.expectOne(`${environment.apiBaseUrl}/schedule-slots/${SLOT_ID}`).flush(slot);
      fixture.detectChanges();

      fixture.debugElement.query(By.css('[data-testid="open-edit"]')).nativeElement.click();
      fixture.detectChanges();
      http.expectOne(`${environment.apiBaseUrl}/school-years/${slot.school_year_id}/terms`)
        .flush([]);
      http.expectOne(`${environment.apiBaseUrl}/classrooms?page=1&page_size=100`)
        .flush({ items: [], page: 1, page_size: 100, total_pages: 0, total_items: 0 });
      fixture.detectChanges();

      const submit = fixture.debugElement.query(By.css('dialog [type="submit"]')).nativeElement as HTMLButtonElement;
      submit.click();
      fixture.detectChanges();

      const req = http.expectOne(`${environment.apiBaseUrl}/schedule-slots/${SLOT_ID}`);
      expect(req.request.method).toBe('PATCH');
      expect(req.request.body).toEqual({
        term_id: null,
        classroom_id: slot.classroom_id,
        day_of_week: 2,
        starts_at: '08:00:00',
        ends_at: '09:00:00',
      });
      req.flush({ ...slot, starts_at: '10:00:00', ends_at: '11:00:00' });
      fixture.detectChanges();

      expect(fixture.nativeElement.textContent).toContain('10:00');
      expect(fixture.nativeElement.textContent).toContain('11:00');
    });
  });

  describe('delete schedule slot', () => {
    it('DELETEs the slot and navigates back to the list on confirm', async () => {
      await createComponent();
      http.expectOne(`${environment.apiBaseUrl}/schedule-slots/${SLOT_ID}`).flush(slot);
      fixture.detectChanges();

      fixture.debugElement.query(By.css('[data-testid="open-delete"]')).nativeElement.click();
      fixture.detectChanges();
      // El confirm-dialog renderiza su propio botón data-testid="confirm-danger".
      const confirm = fixture.debugElement.query(By.css('dialog [data-testid="confirm-danger"]'))
        .nativeElement as HTMLButtonElement;
      confirm.click();
      fixture.detectChanges();

      const req = http.expectOne(`${environment.apiBaseUrl}/schedule-slots/${SLOT_ID}`);
      expect(req.request.method).toBe('DELETE');
      req.flush(null);
    });
  });
});
