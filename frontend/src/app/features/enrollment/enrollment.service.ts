import { HttpClient, HttpParams } from '@angular/common/http';
import { Service, inject } from '@angular/core';
import { Observable } from 'rxjs';

import {
  AvailableTeachersParams,
  CourseResponse,
  CourseSubjectResponse,
  CreateCourseInput,
  CreateCourseSubjectInput,
  CreateEnrollmentInput,
  CreateSpecialistAssignmentInput,
  CreateSubjectInput,
  CreateTeacherAssignmentInput,
  DeleteCourseSubjectParams,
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
  SpecialistAssignmentResponse,
  SubjectResponse,
  TeacherAssignmentResponse,
  UpdateCourseInput,
  UpdateCourseSubjectInput,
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
// El docente (Teacher) ve los cursos donde es homeroom-teacher y los
// listados asociados (course_subjects, teacher_assignments, enrollments de
// esos cursos). El filtrado homeroom se aplica en cliente sobre los datos
// ya cargados (banner + filtro client-side); el backend no aplica
// TeacherScope sobre enrollments (ADR-0009 D4 limita la superficie a
// Grade* + schedule_slots).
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

  createCourseSubject(
    courseId: string,
    input: CreateCourseSubjectInput,
  ): Observable<CourseSubjectResponse> {
    return this.http.post<CourseSubjectResponse>(`/courses/${courseId}/subjects`, input);
  }

  updateCourseSubject(
    courseId: string,
    courseSubjectId: string,
    input: UpdateCourseSubjectInput,
  ): Observable<CourseSubjectResponse> {
    return this.http.patch<CourseSubjectResponse>(
      `/courses/${courseId}/subjects/${courseSubjectId}`,
      input,
    );
  }

  deleteCourseSubject(
    courseId: string,
    courseSubjectId: string,
    params?: DeleteCourseSubjectParams,
  ): Observable<void> {
    return this.http.delete<void>(
      `/courses/${courseId}/subjects/${courseSubjectId}`,
      { params: this.buildParams(params) },
    );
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
