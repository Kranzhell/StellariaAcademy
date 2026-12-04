import { HttpClient, HttpParams } from '@angular/common/http';
import { Service, inject } from '@angular/core';
import { Observable } from 'rxjs';

import {
  CreateScheduleSlotInput,
  ListScheduleSlotsParams,
  Page,
  ScheduleSlotResponse,
  UpdateScheduleSlotInput,
} from './scheduling.types';


@Service()
export class SchedulingService {
  private readonly http = inject(HttpClient);

  listScheduleSlots(params?: ListScheduleSlotsParams): Observable<Page<ScheduleSlotResponse>> {
    return this.http.get<Page<ScheduleSlotResponse>>('/schedule-slots', {
      params: this.buildParams(params),
    });
  }

  getScheduleSlot(id: string): Observable<ScheduleSlotResponse> {
    return this.http.get<ScheduleSlotResponse>(`/schedule-slots/${id}`);
  }

  createScheduleSlot(input: CreateScheduleSlotInput): Observable<ScheduleSlotResponse> {
    return this.http.post<ScheduleSlotResponse>('/schedule-slots', input);
  }

  updateScheduleSlot(
    id: string,
    input: UpdateScheduleSlotInput,
  ): Observable<ScheduleSlotResponse> {
    return this.http.patch<ScheduleSlotResponse>(`/schedule-slots/${id}`, input);
  }

  deleteScheduleSlot(id: string): Observable<void> {
    return this.http.delete<void>(`/schedule-slots/${id}`);
  }

  private buildParams(params?: object): HttpParams {
    let httpParams = new HttpParams();
    if (!params) {
      return httpParams;
    }
    for (const [key, value] of Object.entries(params)) {
      if (value === undefined || value === null || value === '') {
        continue;
      }
      httpParams = httpParams.set(key, String(value));
    }
    return httpParams;
  }
}
