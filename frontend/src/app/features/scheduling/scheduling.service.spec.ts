import { provideHttpClient, withInterceptors } from '@angular/common/http';
import { HttpTestingController, provideHttpClientTesting } from '@angular/common/http/testing';
import { TestBed } from '@angular/core/testing';

import { baseUrlInterceptor } from '@core/http/base-url.interceptor';
import { environment } from '@env/environment';

import {
  CreateClassroomInput,
  CreateScheduleSlotInput,
  UpdateClassroomInput,
  UpdateScheduleSlotInput,
} from './scheduling.types';
import { SchedulingService } from './scheduling.service';

describe('SchedulingService', () => {
  let service: SchedulingService;
  let http: HttpTestingController;

  beforeEach(() => {
    TestBed.configureTestingModule({
      providers: [
        SchedulingService,
        provideHttpClient(withInterceptors([baseUrlInterceptor])),
        provideHttpClientTesting(),
      ],
    });
    service = TestBed.inject(SchedulingService);
    http = TestBed.inject(HttpTestingController);
  });

  afterEach(() => http.verify());

  // ── Classrooms ─────────────────────────────────────────────────────────────

  it('POSTs /classrooms on createClassroom', () => {
    const input: CreateClassroomInput = { code: 'A-101', capacity: 30 };
    service.createClassroom(input).subscribe();
    const req = http.expectOne(`${environment.apiBaseUrl}/classrooms`);
    expect(req.request.method).toBe('POST');
    expect(req.request.body).toEqual(input);
    req.flush({ id: 'c1' });
  });

  it('PATCHes /classrooms/{id} on updateClassroom', () => {
    const input: UpdateClassroomInput = { capacity: 40 };
    service.updateClassroom('c1', input).subscribe();
    const req = http.expectOne(`${environment.apiBaseUrl}/classrooms/c1`);
    expect(req.request.method).toBe('PATCH');
    expect(req.request.body).toEqual(input);
    req.flush({ id: 'c1' });
  });

  it('DELETEs /classrooms/{id} on deleteClassroom', () => {
    service.deleteClassroom('c1').subscribe();
    const req = http.expectOne(`${environment.apiBaseUrl}/classrooms/c1`);
    expect(req.request.method).toBe('DELETE');
    req.flush(null);
  });

  // ── Schedule slots ────────────────────────────────────────────────────────

  it('POSTs /schedule-slots on createScheduleSlot', () => {
    const input: CreateScheduleSlotInput = {
      school_year_id: 'sy1',
      course_id: 'c1',
      course_subject_id: 'cs1',
      teacher_assignment_id: 'ta1',
      day_of_week: 1,
      starts_at: '08:00:00',
      ends_at: '09:00:00',
    };
    service.createScheduleSlot(input).subscribe();
    const req = http.expectOne(`${environment.apiBaseUrl}/schedule-slots`);
    expect(req.request.method).toBe('POST');
    expect(req.request.body).toEqual(input);
    req.flush({ id: 'ss1' });
  });

  it('PATCHes /schedule-slots/{id} on updateScheduleSlot', () => {
    const input: UpdateScheduleSlotInput = { day_of_week: 3 };
    service.updateScheduleSlot('ss1', input).subscribe();
    const req = http.expectOne(`${environment.apiBaseUrl}/schedule-slots/ss1`);
    expect(req.request.method).toBe('PATCH');
    expect(req.request.body).toEqual(input);
    req.flush({ id: 'ss1' });
  });

  it('DELETEs /schedule-slots/{id} on deleteScheduleSlot', () => {
    service.deleteScheduleSlot('ss1').subscribe();
    const req = http.expectOne(`${environment.apiBaseUrl}/schedule-slots/ss1`);
    expect(req.request.method).toBe('DELETE');
    req.flush(null);
  });
});
