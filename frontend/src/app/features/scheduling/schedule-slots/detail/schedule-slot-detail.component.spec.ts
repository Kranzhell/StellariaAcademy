import { ComponentFixture, TestBed } from '@angular/core/testing';
import { provideHttpClient, withInterceptors } from '@angular/common/http';
import { HttpTestingController, provideHttpClientTesting } from '@angular/common/http/testing';
import { provideRouter } from '@angular/router';
import { By } from '@angular/platform-browser';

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
  },
  course_subject: {
    id: '00000000-0000-0000-0000-0000000000c2',
    course_id: '00000000-0000-0000-0000-0000000000c1',
    subject_id: '00000000-0000-0000-0000-0000000000c6',
  },
  teacher_assignment: {
    id: '00000000-0000-0000-0000-0000000000c3',
    course_subject_id: '00000000-0000-0000-0000-0000000000c2',
    employee_id: '00000000-0000-0000-0000-0000000000c7',
    role: 'primary',
    status: 'active',
  },
  classroom: { id: '00000000-0000-0000-0000-0000000000c4', code: 'AULA-1', name: 'Aula 101' },
};

describe('ScheduleSlotDetailComponent', () => {
  let fixture: ComponentFixture<ScheduleSlotDetailComponent>;
  let http: HttpTestingController;

  async function createComponent(): Promise<void> {
    await TestBed.configureTestingModule({
      imports: [ScheduleSlotDetailComponent],
      providers: [
        provideHttpClient(withInterceptors([baseUrlInterceptor])),
        provideHttpClientTesting(),
        provideRouter([]),
      ],
    }).compileComponents();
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
});