import { HttpClient, HttpParams } from '@angular/common/http';
import { Service, inject } from '@angular/core';
import { Observable } from 'rxjs';

import {
  ClassroomResponse,
  CreateClassroomInput,
  CreateScheduleSlotInput,
  ListClassroomsParams,
  ListScheduleSlotsParams,
  Page,
  ScheduleSlotResponse,
  UpdateClassroomInput,
  UpdateScheduleSlotInput,
} from './scheduling.types';

// =============================================================================
// SchedulingService
// =============================================================================
// Cliente HTTP del feature scheduling. Cubre los 12 endpoints del backend
// (Iteración 16 write MVP): 2 listados paginados, 2 gets por id, 2 POST,
// 2 PATCH, 2 DELETE.
//
// El docente (Teacher) ve los slots donde tiene teacher_assignments activas
// (per ADR-0009 D4 + Iteración 10): el backend filtra por TeacherScope. La
// UI solo renderiza lo que el backend devuelve.
//
// Los 4 códigos de error de EXCLUDE GIST se mapean en el frontend via
// scheduleOverlapCopy() (exportado en scheduling.types.ts) para mostrar
// mensajes localized al usuario cuando hay solape.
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

  createClassroom(input: CreateClassroomInput): Observable<ClassroomResponse> {
    return this.http.post<ClassroomResponse>('/classrooms', input);
  }

  updateClassroom(id: string, input: UpdateClassroomInput): Observable<ClassroomResponse> {
    return this.http.patch<ClassroomResponse>(`/classrooms/${id}`, input);
  }

  deleteClassroom(id: string): Observable<void> {
    return this.http.delete<void>(`/classrooms/${id}`);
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
