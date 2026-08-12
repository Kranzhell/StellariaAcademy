import { HttpClient, HttpParams } from '@angular/common/http';
import { Service, inject } from '@angular/core';
import { Observable } from 'rxjs';

import {
  ClassroomResponse,
  ListClassroomsParams,
  ListScheduleSlotsParams,
  Page,
  ScheduleSlotResponse,
} from './scheduling.types';

// =============================================================================
// SchedulingService
// =============================================================================
// Cliente HTTP del feature scheduling. Cubre los 6 endpoints GET del backend
// (read-only MVP, Iteración 12): 2 listados paginados, 2 gets por id, 2
// sub-recursos (vacío en esta iteración; los POST/PATCH/DELETE se difieren
// junto con las validaciones EXCLUDE GIST).
//
// El docente (Teacher) ve los slots donde tiene teacher_assignments activas
// (per ADR-0009 D4 + Iteración 10): el backend filtra por TeacherScope. La
// UI solo renderiza lo que el backend devuelve.
// =============================================================================

@Service()
export class SchedulingService {
  private readonly http = inject(HttpClient);

  // ── Classrooms ─────────────────────────────────────────────────────────────

  listClassrooms(params?: ListClassroomsParams): Observable<Page<ClassroomResponse>> {
    return this.http.get<Page<ClassroomResponse>>('/classrooms', {
      params: this.buildParams(params),
    });
  }

  getClassroom(id: string): Observable<ClassroomResponse> {
    return this.http.get<ClassroomResponse>(`/classrooms/${id}`);
  }

  // ── Schedule slots ────────────────────────────────────────────────────────

  listScheduleSlots(params?: ListScheduleSlotsParams): Observable<Page<ScheduleSlotResponse>> {
    return this.http.get<Page<ScheduleSlotResponse>>('/schedule-slots', {
      params: this.buildParams(params),
    });
  }

  getScheduleSlot(id: string): Observable<ScheduleSlotResponse> {
    return this.http.get<ScheduleSlotResponse>(`/schedule-slots/${id}`);
  }

  // ── Helpers ────────────────────────────────────────────────────────────────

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