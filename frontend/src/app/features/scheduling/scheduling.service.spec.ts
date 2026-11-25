import { provideHttpClient, withInterceptors } from '@angular/common/http';
import { HttpTestingController, provideHttpClientTesting } from '@angular/common/http/testing';
import { TestBed } from '@angular/core/testing';

import { baseUrlInterceptor } from '@core/http/base-url.interceptor';
import { environment } from '@env/environment';

import {
  CreateScheduleSlotInput,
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

  it('POSTs /schedule-slots on createScheduleSlot without derived fields', () => {
    const input: CreateScheduleSlotInput = {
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
    expect(req.request.body.school_year_id).toBeUndefined();
    req.flush({ id: 'ss1' });
  });

  it('listScheduleSlots forwards the filters as query params', () => {
    service
      .listScheduleSlots({ page: 1, page_size: 25, day_of_week: 3, course_id: 'c1' })
      .subscribe();
    const req = http.expectOne(
      (r) =>
        r.url === `${environment.apiBaseUrl}/schedule-slots` &&
        r.params.get('page') === '1' &&
        r.params.get('page_size') === '25' &&
        r.params.get('day_of_week') === '3' &&
        r.params.get('course_id') === 'c1',
    );
    req.flush({ items: [], page: 1, page_size: 25, total_pages: 0, total_items: 0 });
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
