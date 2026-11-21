import { HttpClient, HttpParams } from '@angular/common/http';
import { Service, inject } from '@angular/core';
import { Observable } from 'rxjs';

import {
  CreateEmployeeFullRequest,
  CreateEmployeeFullResponse,
  CreateEmployeeRequest,
  CreateGuardianRequest,
  CreateStudentFullRequest,
  CreateStudentFullResponse,
  CreateStudentRequest,
  EmployeeResponse,
  GuardianResponse,
  LinkGuardianRequest,
  ListEmployeesParams,
  ListGuardiansParams,
  ListPeopleParams,
  ListStudentGuardiansParams,
  ListStudentsParams,
  Page,
  PeopleSearchParams,
  PersonInput,
  PersonProfilesResponse,
  PersonSearchHit,
  PersonResponse,
  StudentGuardianResponse,
  StudentResponse,
  UpdateEmployeeRequest,
  UpdateGuardianRequest,
  UpdatePersonRequest,
  UpdateStudentRequest,
} from './directory.types';

// =============================================================================
// DirectoryService
// =============================================================================
// Cliente HTTP del feature directory. Cubre los 17 endpoints del backend:
// 5 listados paginados, 4 creates, 4 soft-deletes, 4 gets, 1 link, 1 unlink,
// 1 nested list. NO guarda estado: la paginacion la gestiona cada componente
// que invoca los listados.
// =============================================================================

@Service()
export class DirectoryService {
  private readonly http = inject(HttpClient);

  // ── Personas ────────────────────────────────────────────────────────

  listPeople(params?: ListPeopleParams): Observable<Page<PersonResponse>> {
    return this.http.get<Page<PersonResponse>>('/people', { params: this.buildParams(params) });
  }

  getPerson(id: string): Observable<PersonResponse> {
    return this.http.get<PersonResponse>(`/people/${id}`);
  }

  createPerson(input: PersonInput): Observable<PersonResponse> {
    return this.http.post<PersonResponse>('/people', input);
  }

  softDeletePerson(id: string): Observable<void> {
    return this.http.delete<void>(`/people/${id}`);
  }

  updatePerson(id: string, input: UpdatePersonRequest): Observable<PersonResponse> {
    return this.http.patch<PersonResponse>(`/people/${id}`, input);
  }

  getPersonProfiles(id: string): Observable<PersonProfilesResponse> {
    return this.http.get<PersonProfilesResponse>(`/people/${id}/profiles`);
  }

  /** Buscador por documento exacto o texto libre (máx. 10 resultados). */
  searchPeople(params: PeopleSearchParams): Observable<{ items: PersonSearchHit[] }> {
    return this.http.get<{ items: PersonSearchHit[] }>('/people/search', {
      params: this.buildParams(params),
    });
  }

  // ── Empleados ────────────────────────────────────────────────────────

  listEmployees(params?: ListEmployeesParams): Observable<Page<EmployeeResponse>> {
    return this.http.get<Page<EmployeeResponse>>('/employees', {
      params: this.buildParams(params),
    });
  }

  getEmployee(id: string): Observable<EmployeeResponse> {
    return this.http.get<EmployeeResponse>(`/employees/${id}`);
  }

  createEmployee(input: CreateEmployeeRequest): Observable<EmployeeResponse> {
    return this.http.post<EmployeeResponse>('/employees', input);
  }

  /** Alta atómica de empleado + cuenta de acceso opcional (1 transacción). */
  createEmployeeFull(input: CreateEmployeeFullRequest): Observable<CreateEmployeeFullResponse> {
    return this.http.post<CreateEmployeeFullResponse>('/employees/full', input);
  }

  softDeleteEmployee(id: string): Observable<void> {
    return this.http.delete<void>(`/employees/${id}`);
  }

  updateEmployee(id: string, input: UpdateEmployeeRequest): Observable<EmployeeResponse> {
    return this.http.patch<EmployeeResponse>(`/employees/${id}`, input);
  }

  // ── Estudiantes ──────────────────────────────────────────────────────

  listStudents(params?: ListStudentsParams): Observable<Page<StudentResponse>> {
    return this.http.get<Page<StudentResponse>>('/students', {
      params: this.buildParams(params),
    });
  }

  getStudent(id: string): Observable<StudentResponse> {
    return this.http.get<StudentResponse>(`/students/${id}`);
  }

  createStudent(input: CreateStudentRequest): Observable<StudentResponse> {
    return this.http.post<StudentResponse>('/students', input);
  }

  /** Alta atómica de estudiante + representantes + matrícula (1 transacción). */
  createStudentFull(input: CreateStudentFullRequest): Observable<CreateStudentFullResponse> {
    return this.http.post<CreateStudentFullResponse>('/students/full', input);
  }

  softDeleteStudent(id: string): Observable<void> {
    return this.http.delete<void>(`/students/${id}`);
  }

  updateStudent(id: string, input: UpdateStudentRequest): Observable<StudentResponse> {
    return this.http.patch<StudentResponse>(`/students/${id}`, input);
  }

  listStudentGuardians(
    studentId: string,
    params?: ListStudentGuardiansParams,
  ): Observable<Page<StudentGuardianResponse>> {
    return this.http.get<Page<StudentGuardianResponse>>(
      `/students/${studentId}/guardians`,
      { params: this.buildParams(params) },
    );
  }

  linkGuardian(studentId: string, input: LinkGuardianRequest): Observable<StudentGuardianResponse> {
    return this.http.post<StudentGuardianResponse>(`/students/${studentId}/guardians`, input);
  }

  unlinkGuardian(studentId: string, guardianId: string): Observable<void> {
    return this.http.delete<void>(`/students/${studentId}/guardians/${guardianId}`);
  }

  // ── Representantes ───────────────────────────────────────────────────

  listGuardians(params?: ListGuardiansParams): Observable<Page<GuardianResponse>> {
    return this.http.get<Page<GuardianResponse>>('/guardians', {
      params: this.buildParams(params),
    });
  }

  getGuardian(id: string): Observable<GuardianResponse> {
    return this.http.get<GuardianResponse>(`/guardians/${id}`);
  }

  createGuardian(input: CreateGuardianRequest): Observable<GuardianResponse> {
    return this.http.post<GuardianResponse>('/guardians', input);
  }

  softDeleteGuardian(id: string): Observable<void> {
    return this.http.delete<void>(`/guardians/${id}`);
  }

  updateGuardian(id: string, input: UpdateGuardianRequest): Observable<GuardianResponse> {
    return this.http.patch<GuardianResponse>(`/guardians/${id}`, input);
  }

  // ── Helpers ──────────────────────────────────────────────────────────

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