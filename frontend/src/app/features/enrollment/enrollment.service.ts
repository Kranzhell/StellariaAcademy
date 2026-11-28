import { HttpClient, HttpParams } from '@angular/common/http';
import { Service, inject } from '@angular/core';
import { Observable } from 'rxjs';

import {
  AvailableTeachersParams,
  ChangeSectionInput,
  CourseResponse,
  CourseSubjectResponse,
  CreateCourseInput,
  CreateEnrollmentInput,
  CreateSpecialistAssignmentInput,
  CreateSubjectInput,
  CreateTeacherAssignmentInput,
  DeleteSpecialistAssignmentParams,
  EmployeeSummary,
  EnrollmentResponse,
  ListCourseSubjectsParams,
  ListCoursesParams,
  ListEnrollmentsParams,
  ListSpecialistAssignmentsParams,
  ListSubjectsParams,
  ListTeacherAssignmentsParams,
  Page,
  PromoteBatchInput,
  PromoteBatchResponse,
  SpecialistAssignmentResponse,
  SubjectResponse,
  TeacherAssignmentResponse,
  UpdateCourseInput,
  UpdateEnrollmentStatusInput,
  UpdateSubjectInput,
  UpdateTeacherAssignmentInput,
} from './enrollment.types';

// =============================================================================
// EnrollmentService
// =============================================================================
// Cliente HTTP del feature enrollment. Cubre los endpoints de materias, cursos,
// materias de curso, asignaciones docentes, especialistas del año y matrículas:
// listados paginados, gets por id, POST, PATCH y DELETE. Los especialistas se
// asignan por año (`/specialist-assignments`) y no por materia de curso.
//
// El alcance del docente lo recorta el servidor en `GET /courses` y
// `GET /enrollments` (TeacherScope); el banner de la UI solo lo anuncia.
// Los listados resuelven la búsqueda en servidor mediante `?q=`, que
// `buildParams` serializa de forma genérica para todos los endpoints.
// =============================================================================

@Service()
export class EnrollmentService {
  private readonly http = inject(HttpClient);

  // ── Subjects ───────────────────────────────────────────────────────────────

  listSubjects(params?: ListSubjectsParams): Observable<Page<SubjectResponse>> {
    return this.http.get<Page<SubjectResponse>>('/subjects', {
      params: this.buildParams(params),
    });
  }

  getSubject(id: string): Observable<SubjectResponse> {
    return this.http.get<SubjectResponse>(`/subjects/${id}`);
  }

  createSubject(input: CreateSubjectInput): Observable<SubjectResponse> {
    return this.http.post<SubjectResponse>('/subjects', input);
  }

  updateSubject(id: string, input: UpdateSubjectInput): Observable<SubjectResponse> {
    return this.http.patch<SubjectResponse>(`/subjects/${id}`, input);
  }

  deleteSubject(id: string): Observable<void> {
    return this.http.delete<void>(`/subjects/${id}`);
  }

  // ── Courses ────────────────────────────────────────────────────────────────

  listCourses(params?: ListCoursesParams): Observable<Page<CourseResponse>> {
    return this.http.get<Page<CourseResponse>>('/courses', {
      params: this.buildParams(params),
    });
  }

  getCourse(id: string): Observable<CourseResponse> {
    return this.http.get<CourseResponse>(`/courses/${id}`);
  }

  createCourse(input: CreateCourseInput): Observable<CourseResponse> {
    return this.http.post<CourseResponse>('/courses', input);
  }

  updateCourse(id: string, input: UpdateCourseInput): Observable<CourseResponse> {
    return this.http.patch<CourseResponse>(`/courses/${id}`, input);
  }

  deleteCourse(id: string): Observable<void> {
    return this.http.delete<void>(`/courses/${id}`);
  }

  // ── Course subjects (sub-recurso de /courses/{id}/subjects) ──────────────

  listCourseSubjects(
    courseId: string,
    params?: ListCourseSubjectsParams,
  ): Observable<Page<CourseSubjectResponse>> {
    return this.http.get<Page<CourseSubjectResponse>>(`/courses/${courseId}/subjects`, {
      params: this.buildParams(params),
    });
  }

  // ── Teacher assignments ──────────────────────────────────────────────────

  listTeacherAssignments(
    params?: ListTeacherAssignmentsParams,
  ): Observable<Page<TeacherAssignmentResponse>> {
    return this.http.get<Page<TeacherAssignmentResponse>>('/teacher-assignments', {
      params: this.buildParams(params),
    });
  }

  getTeacherAssignment(id: string): Observable<TeacherAssignmentResponse> {
    return this.http.get<TeacherAssignmentResponse>(`/teacher-assignments/${id}`);
  }

  createTeacherAssignment(
    input: CreateTeacherAssignmentInput,
  ): Observable<TeacherAssignmentResponse> {
    return this.http.post<TeacherAssignmentResponse>('/teacher-assignments', input);
  }

  updateTeacherAssignment(
    id: string,
    input: UpdateTeacherAssignmentInput,
  ): Observable<TeacherAssignmentResponse> {
    return this.http.patch<TeacherAssignmentResponse>(`/teacher-assignments/${id}`, input);
  }

  deleteTeacherAssignment(id: string): Observable<void> {
    return this.http.delete<void>(`/teacher-assignments/${id}`);
  }

  // ── Specialist assignments (especialista del año) ─────────────────────────

  listSpecialistAssignments(
    params?: ListSpecialistAssignmentsParams,
  ): Observable<Page<SpecialistAssignmentResponse>> {
    return this.http.get<Page<SpecialistAssignmentResponse>>('/specialist-assignments', {
      params: this.buildParams(params),
    });
  }

  createSpecialistAssignment(
    input: CreateSpecialistAssignmentInput,
  ): Observable<SpecialistAssignmentResponse> {
    return this.http.post<SpecialistAssignmentResponse>('/specialist-assignments', input);
  }

  deleteSpecialistAssignment(params: DeleteSpecialistAssignmentParams): Observable<void> {
    return this.http.delete<void>('/specialist-assignments', {
      params: this.buildParams(params),
    });
  }

  availableTeachers(params: AvailableTeachersParams): Observable<EmployeeSummary[]> {
    return this.http.get<EmployeeSummary[]>('/specialist-assignments/available-teachers', {
      params: this.buildParams(params),
    });
  }

  // ── Enrollments ───────────────────────────────────────────────────────────

  listEnrollments(params?: ListEnrollmentsParams): Observable<Page<EnrollmentResponse>> {
    return this.http.get<Page<EnrollmentResponse>>('/enrollments', {
      params: this.buildParams(params),
    });
  }

  getEnrollment(id: string): Observable<EnrollmentResponse> {
    return this.http.get<EnrollmentResponse>(`/enrollments/${id}`);
  }

  createEnrollment(input: CreateEnrollmentInput): Observable<EnrollmentResponse> {
    return this.http.post<EnrollmentResponse>('/enrollments', input);
  }

  updateEnrollmentStatus(
    id: string,
    input: UpdateEnrollmentStatusInput,
  ): Observable<EnrollmentResponse> {
    return this.http.patch<EnrollmentResponse>(`/enrollments/${id}`, input);
  }

  /** Mueve la matrícula a otra sección del mismo nivel y año (ADR-0027). */
  changeSection(
    id: string,
    input: ChangeSectionInput,
  ): Observable<EnrollmentResponse> {
    return this.http.patch<EnrollmentResponse>(`/enrollments/${id}/section`, input);
  }

  /** Promueve en lote una sección cerrada al curso destino elegido. */
  promoteBatch(input: PromoteBatchInput): Observable<PromoteBatchResponse> {
    return this.http.post<PromoteBatchResponse>('/enrollments/promote-batch', input);
  }

  deleteEnrollment(id: string): Observable<void> {
    return this.http.delete<void>(`/enrollments/${id}`);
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
