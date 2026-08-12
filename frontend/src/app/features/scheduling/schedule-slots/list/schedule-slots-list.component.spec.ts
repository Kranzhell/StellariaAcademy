import { ComponentFixture, TestBed } from '@angular/core/testing';
import { provideHttpClient, withInterceptors } from '@angular/common/http';
import { HttpTestingController, provideHttpClientTesting } from '@angular/common/http/testing';
import { provideRouter } from '@angular/router';
import { By } from '@angular/platform-browser';

import { baseUrlInterceptor } from '@core/http/base-url.interceptor';
import { Page, ScheduleSlotResponse } from '@features/scheduling/scheduling.types';
import { environment } from '@env/environment';

import { ScheduleSlotsListComponent } from './schedule-slots-list.component';

const slot = (id: string): ScheduleSlotResponse => ({
  id,
  school_year_id: '00000000-0000-0000-0000-0000000000b1',
  term_id: null,
  course_id: '00000000-0000-0000-0000-0000000000c1',
  course_subject_id: '00000000-0000-0000-0000-0000000000c2',
  teacher_assignment_id: '00000000-0000-0000-0000-0000000000c3',
  classroom_id: '00000000-0000-0000-0000-0000000000c4',
  day_of_week: 1,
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
});

const emptyPage: Page<ScheduleSlotResponse> = { items: [], next_cursor: null };

describe('ScheduleSlotsListComponent', () => {
  let fixture: ComponentFixture<ScheduleSlotsListComponent>;
  let http: HttpTestingController;

  async function createComponent(): Promise<void> {
    await TestBed.configureTestingModule({
      imports: [ScheduleSlotsListComponent],
      providers: [
        provideHttpClient(withInterceptors([baseUrlInterceptor])),
        provideHttpClientTesting(),
        provideRouter([]),
      ],
    }).compileComponents();
    fixture = TestBed.createComponent(ScheduleSlotsListComponent);
    http = TestBed.inject(HttpTestingController);
    fixture.detectChanges();
  }

  afterEach(() => http.verify());

  it('fetches the first page on init without query params', async () => {
    await createComponent();
    const req = http.expectOne(`${environment.apiBaseUrl}/schedule-slots`);
    expect(req.request.method).toBe('GET');
    req.flush(emptyPage);
  });

  it('shows an empty state when no slots are returned', async () => {
    await createComponent();
    http.expectOne(`${environment.apiBaseUrl}/schedule-slots`).flush(emptyPage);
    fixture.detectChanges();
    expect(fixture.debugElement.query(By.css('[data-testid="empty"]'))).not.toBeNull();
  });

  it('renders one card per slot with link to the detail and weekday label', async () => {
    await createComponent();
    http.expectOne(`${environment.apiBaseUrl}/schedule-slots`).flush({
      items: [slot('00000000-0000-0000-0000-000000000001')],
      next_cursor: null,
    });
    fixture.detectChanges();
    const cards = fixture.debugElement.queryAll(
      By.css('a[href*="/scheduling/schedule-slots/"]'),
    );
    expect(cards.length).toBe(1);
    expect(cards[0].nativeElement.textContent).toContain('Lunes');
    expect(cards[0].nativeElement.textContent).toContain('08:00–09:00');
  });

  it('shows a Load more button when next_cursor is non-null', async () => {
    await createComponent();
    http.expectOne(`${environment.apiBaseUrl}/schedule-slots`).flush({
      items: [slot('00000000-0000-0000-0000-000000000001')],
      next_cursor: 'opaque-token',
    });
    fixture.detectChanges();
    expect(fixture.debugElement.query(By.css('[data-testid="load-more"]'))).not.toBeNull();
  });
});